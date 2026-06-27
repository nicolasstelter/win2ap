using NAudio.CoreAudioApi;
using NAudio.CoreAudioApi.Interfaces;
using NAudio.Wave;
using NAudio.Wave.SampleProviders;

namespace TuneBladePi.Core.Audio;

/// <summary>
/// Captures a Windows render endpoint via WASAPI loopback and presents it as
/// 44.1 kHz / 16-bit / stereo PCM (the RAOP wire format), resampling on the fly
/// from whatever the device's mix format happens to be (commonly 48 kHz 32-bit
/// float) and folding surround layouts down to stereo.
///
/// Pipeline: WasapiLoopbackCapture (push) -> BufferedWaveProvider -> downmix to
/// stereo -> resample to the target rate (WDL) -> pulled out as S16 by
/// <see cref="ReadPcm16"/>.
///
/// The endpoint to capture is chosen by id; when none is given the source follows
/// the Windows default output and transparently re-opens the capture if the user
/// switches the system default device mid-stream.
/// </summary>
public sealed class WasapiLoopbackSource : IAudioSource, IMMNotificationClient
{
    private readonly int _targetRate;
    private readonly string? _renderDeviceId;   // null/empty => follow the system default
    private readonly object _gate = new();

    private MMDeviceEnumerator? _enumerator;
    private WasapiLoopbackCapture? _capture;
    private BufferedWaveProvider? _buffer;
    private ISampleProvider? _pipeline;   // downmixed, resampled, target-rate, stereo, float
    private float[] _scratch = [];
    private volatile bool _running;
    private volatile bool _disposed;
    private bool _followDefault;
    private string? _activeDeviceId;

    // ---- Clock-drift compensation (§2.3) ----------------------------------
    // The capture device's crystal and the PC wall-clock that paces the RTP
    // sender differ by a few ppm, so over a long session the ring buffer slowly
    // fills (→ overflow/discard) or drains (→ underrun/silence). A drift
    // resampler at the tail of the pipeline micro-adjusts its rate to hold the
    // buffer near this target, trading an inaudible pitch nudge for no glitches.
    private const double DriftTargetMs = 30;
    private DriftResampler? _drift;
    private readonly System.Diagnostics.Stopwatch _diag = System.Diagnostics.Stopwatch.StartNew();
    private long _lastDiagMs;

    public int SampleRate => _targetRate;
    public int Channels => 2;

    /// <summary>Current capture ring-buffer depth in milliseconds (diagnostics).</summary>
    public double BufferedMilliseconds => _buffer?.BufferedDuration.TotalMilliseconds ?? 0;

    /// <summary>Current drift-compensation resample factor (~1.0; diagnostics).</summary>
    public double DriftRatio => _drift?.CurrentRatio ?? 1.0;

    /// <summary>Optional diagnostics (device opened, default-output switched, …).</summary>
    public event Action<string>? Log;

    /// <param name="targetSampleRate">Output sample rate (RAOP uses 44100).</param>
    /// <param name="renderDeviceId">
    /// WASAPI render endpoint id to capture, or null/empty to follow the system default.
    /// </param>
    public WasapiLoopbackSource(int targetSampleRate = 44100, string? renderDeviceId = null)
    {
        _targetRate = targetSampleRate;
        _renderDeviceId = string.IsNullOrWhiteSpace(renderDeviceId) ? null : renderDeviceId;
    }

    public void Start()
    {
        lock (_gate)
        {
            if (_running) return;

            _enumerator = new MMDeviceEnumerator();
            _followDefault = _renderDeviceId is null;

            var device = ResolveDevice(_enumerator, _renderDeviceId, out _activeDeviceId);
            OpenCapture(device);
            _running = true;

            // Follow the system default output: re-open if the user switches it.
            try { _enumerator.RegisterEndpointNotificationCallback(this); }
            catch { /* notifications are a nicety, not required */ }
        }
    }

    /// <summary>
    /// Resolve the endpoint to capture. A specific id wins when it is still
    /// present and active; otherwise (or for follow-default) the current
    /// multimedia render default is used. Returns null only when the machine has
    /// no usable render endpoint at all (the source then yields silence).
    /// </summary>
    private static MMDevice? ResolveDevice(MMDeviceEnumerator en, string? id, out string? activeId)
    {
        if (id is not null)
        {
            try
            {
                var d = en.GetDevice(id);
                if (d is { State: DeviceState.Active }) { activeId = d.ID; return d; }
            }
            catch { /* unplugged / invalid id -> fall back to default */ }
        }
        try
        {
            var def = en.GetDefaultAudioEndpoint(DataFlow.Render, Role.Multimedia);
            activeId = def?.ID;
            return def;
        }
        catch { activeId = null; return null; }
    }

    /// <summary>Build and start a capture chain for <paramref name="device"/>. Caller holds <see cref="_gate"/>.</summary>
    private void OpenCapture(MMDevice? device)
    {
        if (device is null)
        {
            // No endpoint available — stay alive and emit silence until one appears.
            _capture = null; _buffer = null; _pipeline = null; _drift = null;
            Log?.Invoke("No active render endpoint; streaming silence.");
            return;
        }

        _capture = new WasapiLoopbackCapture(device);
        var srcFormat = _capture.WaveFormat;

        // A generous ring buffer (~2 s) so brief scheduling hiccups in the pull
        // loop don't drop capture data. Discard-on-overflow keeps us from ever
        // blocking the capture thread.
        var buffer = new BufferedWaveProvider(srcFormat)
        {
            BufferDuration = TimeSpan.FromMilliseconds(120),
            DiscardOnBufferOverflow = true,
        };
        _buffer = buffer;

        ISampleProvider sample = buffer.ToSampleProvider();

        // Force stereo before resampling so channel count is deterministic.
        if (sample.WaveFormat.Channels == 1)
            sample = new MonoToStereoSampleProvider(sample);
        else if (sample.WaveFormat.Channels > 2)
            sample = new StereoFromMultiChannel(sample);

        if (sample.WaveFormat.SampleRate != _targetRate)
            sample = new WdlResamplingSampleProvider(sample, _targetRate);

        // Tail stage: nudge the rate by ≤±0.3% to hold the ring buffer near its
        // target depth, cancelling slow capture-vs-wall-clock crystal drift (§2.3).
        _drift = new DriftResampler(sample, () => buffer.BufferedDuration.TotalMilliseconds, DriftTargetMs);
        sample = _drift;

        _pipeline = sample;

        _capture.DataAvailable += OnDataAvailable;
        _capture.StartRecording();
        Log?.Invoke($"Capturing \"{device.FriendlyName}\" ({srcFormat.SampleRate} Hz, {srcFormat.Channels}ch).");
    }

    /// <summary>Tear down the current capture chain. Caller holds <see cref="_gate"/>.</summary>
    private void CloseCapture()
    {
        if (_capture is not null)
        {
            _capture.DataAvailable -= OnDataAvailable;
            try { _capture.StopRecording(); } catch { /* device gone */ }
            _capture.Dispose();
            _capture = null;
        }
        _buffer = null;
        _pipeline = null;
        _drift = null;
    }

    private void OnDataAvailable(object? sender, WaveInEventArgs e)
    {
        // Push raw device bytes into the ring buffer; the pull side downmixes/resamples.
        _buffer?.AddSamples(e.Buffer, 0, e.BytesRecorded);
    }

    public int ReadPcm16(short[] buffer, int offset, int count)
    {
        var pipeline = _pipeline;
        if (!_running || pipeline is null)
        {
            Array.Clear(buffer, offset, count);
            return count;
        }

        if (_scratch.Length < count)
            _scratch = new float[count];

        int got = pipeline.Read(_scratch, 0, count);   // 0 when nothing is playing

        for (int i = 0; i < got; i++)
        {
            float s = Math.Clamp(_scratch[i], -1f, 1f);
            buffer[offset + i] = (short)(s * 32767f);
        }
        if (got < count)                                 // starved -> pad silence
            Array.Clear(buffer, offset + got, count - got);

        MaybeLogDrift();
        return count;
    }

    /// <summary>
    /// Emit a buffer-depth / drift-factor diagnostic at most every 15 s, and only
    /// while drift compensation is actually nudging the rate — a healthy session
    /// (factor pinned at 1.0 inside the dead-band) stays quiet.
    /// </summary>
    private void MaybeLogDrift()
    {
        long now = _diag.ElapsedMilliseconds;
        if (now - _lastDiagMs < 15_000) return;
        _lastDiagMs = now;

        double ratio = _drift?.CurrentRatio ?? 1.0;
        if (Math.Abs(ratio - 1.0) <= 1e-5) return;       // not compensating; nothing to say
        Log?.Invoke($"clock drift: buffer {BufferedMilliseconds:F0} ms, resampling {ratio:F4}×");
    }

    // ---- IMMNotificationClient: follow the default output across hot-changes ----

    void IMMNotificationClient.OnDefaultDeviceChanged(DataFlow flow, Role role, string defaultDeviceId)
    {
        if (_disposed || !_followDefault) return;
        if (flow != DataFlow.Render || role != Role.Multimedia) return;
        if (string.Equals(defaultDeviceId, _activeDeviceId, StringComparison.OrdinalIgnoreCase)) return;

        // Re-open off the COM callback thread to avoid re-entrancy/deadlock.
        Task.Run(ReopenDefault);
    }

    private void ReopenDefault()
    {
        lock (_gate)
        {
            if (!_running || !_followDefault || _enumerator is null) return;
            var device = ResolveDevice(_enumerator, null, out _activeDeviceId);
            CloseCapture();
            OpenCapture(device);
        }
    }

    void IMMNotificationClient.OnDeviceStateChanged(string deviceId, DeviceState newState) { }
    void IMMNotificationClient.OnDeviceAdded(string pwstrDeviceId) { }
    void IMMNotificationClient.OnDeviceRemoved(string deviceId) { }
    void IMMNotificationClient.OnPropertyValueChanged(string pwstrDeviceId, PropertyKey key) { }

    public void Stop()
    {
        lock (_gate)
        {
            if (_enumerator is not null)
            {
                try { _enumerator.UnregisterEndpointNotificationCallback(this); } catch { }
            }
            _running = false;
            CloseCapture();
            if (_enumerator is not null) { _enumerator.Dispose(); _enumerator = null; }
        }
    }

    public void Dispose() { _disposed = true; Stop(); }
}

/// <summary>
/// Folds a &gt;2-channel WASAPI mix down to stereo with an ITU-R BS.775 style
/// matrix, so surround content keeps its dialogue (centre) and ambience
/// (surrounds) instead of silently dropping everything past front L/R:
///
///   L' = FL + 0.707·FC + 0.707·BL + 0.707·SL
///   R' = FR + 0.707·FC + 0.707·BR + 0.707·SR     (LFE is discarded)
///
/// The front pair is deliberately kept at unity: the common loopback case is
/// plain stereo content playing on a surround endpoint (centre/surround silent),
/// and that must not be attenuated. Genuine surround peaks that exceed full scale
/// are hard-limited per sample on the way out — far less invasive than the ~7 dB
/// cut a fully normalised matrix would impose on everyday stereo.
///
/// Channel positions assume the canonical WASAPI/KSAUDIO order
/// (FL, FR, FC, LFE, BL, BR, SL, SR), which is what shared-mode loopback presents.
/// </summary>
internal sealed class StereoFromMultiChannel : ISampleProvider
{
    private const float Center = 0.7071068f;    // -3 dB
    private const float Surround = 0.7071068f;   // -3 dB

    private readonly ISampleProvider _source;
    private readonly int _srcChannels;
    private readonly float[] _gainsL;
    private readonly float[] _gainsR;
    private float[] _buf = [];

    public WaveFormat WaveFormat { get; }

    public StereoFromMultiChannel(ISampleProvider source)
    {
        _source = source;
        _srcChannels = source.WaveFormat.Channels;
        WaveFormat = WaveFormat.CreateIeeeFloatWaveFormat(source.WaveFormat.SampleRate, 2);
        (_gainsL, _gainsR) = BuildDownmix(_srcChannels);
    }

    /// <summary>
    /// Per-source-channel contribution to the left/right outputs for the canonical
    /// channel order. Channels beyond what we recognise are ignored.
    /// </summary>
    internal static (float[] L, float[] R) BuildDownmix(int channels)
    {
        var l = new float[channels];
        var r = new float[channels];

        if (channels > 0) l[0] = 1f;                       // FL
        if (channels > 1) r[1] = 1f;                       // FR
        if (channels > 2) { l[2] = Center; r[2] = Center; } // FC -> both
        // index 3 = LFE -> dropped
        if (channels > 4) l[4] = Surround;                 // BL
        if (channels > 5) r[5] = Surround;                 // BR
        if (channels > 6) l[6] = Surround;                 // SL (7.1)
        if (channels > 7) r[7] = Surround;                 // SR (7.1)

        return (l, r);
    }

    public int Read(float[] buffer, int offset, int count)
    {
        int frames = count / 2;
        int srcNeeded = frames * _srcChannels;
        if (_buf.Length < srcNeeded) _buf = new float[srcNeeded];

        int srcRead = _source.Read(_buf, 0, srcNeeded);
        int srcFrames = srcRead / _srcChannels;

        for (int f = 0; f < srcFrames; f++)
        {
            int baseIdx = f * _srcChannels;
            float left = 0f, right = 0f;
            for (int c = 0; c < _srcChannels; c++)
            {
                float s = _buf[baseIdx + c];
                left += s * _gainsL[c];
                right += s * _gainsR[c];
            }
            buffer[offset + f * 2] = Math.Clamp(left, -1f, 1f);
            buffer[offset + f * 2 + 1] = Math.Clamp(right, -1f, 1f);
        }
        return srcFrames * 2;
    }
}

/// <summary>
/// A tail-end async resampler that runs at a factor very close to 1.0, driven by a
/// proportional controller watching the capture ring-buffer depth (§2.3). It cancels
/// the slow drift between the capture device's crystal and the PC wall-clock that
/// paces the RTP sender: when the buffer trends full it consumes input slightly
/// faster (factor &gt; 1) to drain it, and slightly slower when it trends empty.
///
/// The factor has only ±0.3% authority and is held at <em>exactly</em> 1.0 — a
/// bit-exact passthrough — inside a dead-band around the target depth, so a healthy
/// short session is never touched. Heavy smoothing of the depth error keeps WASAPI's
/// chunky delivery from wobbling the pitch. Linear interpolation is more than
/// adequate at these ratios and keeps the per-sample cost trivial.
/// </summary>
internal sealed class DriftResampler : ISampleProvider
{
    private const double MaxDeviation = 0.003;      // ±0.3% rate authority
    private const double DeadbandMs = 40;           // exact 1.0× within ±this of the target
    private const double CorrectionRangeMs = 200;   // ms past the dead-band for full authority
    private const double Smoothing = 0.02;          // EMA weight on the depth error (per Read)
    private const int ChunkFrames = 256;            // input frames pulled per refill

    private readonly ISampleProvider _source;
    private readonly Func<double> _bufferedMs;
    private readonly double _targetMs;
    private readonly int _channels;

    private float[] _in = [];
    private int _inValid;          // valid frames currently held in _in
    private double _pos;           // fractional read cursor, in frames, into _in
    private double _ratio = 1.0;
    private double _smoothedError;

    public WaveFormat WaveFormat { get; }

    /// <summary>Most recent resample factor (~1.0), for diagnostics.</summary>
    public double CurrentRatio => _ratio;

    public DriftResampler(ISampleProvider source, Func<double> bufferedMs, double targetMs)
    {
        _source = source;
        _bufferedMs = bufferedMs;
        _targetMs = targetMs;
        _channels = source.WaveFormat.Channels;
        WaveFormat = source.WaveFormat;
    }

    public int Read(float[] buffer, int offset, int count)
    {
        UpdateRatio();

        int outFrames = count / _channels;
        int produced = 0;

        for (int j = 0; j < outFrames; j++)
        {
            int i0 = (int)_pos;
            if (i0 + 1 >= _inValid && !Refill(ref i0))
                break;   // source starved; the caller pads the remainder with silence

            double frac = _pos - i0;
            int b0 = i0 * _channels;
            int b1 = b0 + _channels;
            int outIdx = offset + produced * _channels;
            for (int c = 0; c < _channels; c++)
            {
                float a = _in[b0 + c];
                buffer[outIdx + c] = a + (float)((_in[b1 + c] - a) * frac);
            }

            produced++;
            _pos += _ratio;
        }

        return produced * _channels;
    }

    /// <summary>
    /// Recompute the resample factor from the smoothed buffer-depth error. Positive
    /// error (buffer too full) yields a factor &gt; 1 so we drain it; a dead-band
    /// pins the factor at exactly 1.0 while the depth is close to target.
    /// </summary>
    private void UpdateRatio()
    {
        double error = _bufferedMs() - _targetMs;
        _smoothedError += (error - _smoothedError) * Smoothing;

        double mag = Math.Abs(_smoothedError) - DeadbandMs;
        if (mag <= 0)
        {
            _ratio = 1.0;
            return;
        }
        double authority = Math.Min(mag / CorrectionRangeMs, 1.0) * MaxDeviation;
        _ratio = 1.0 + Math.Sign(_smoothedError) * authority;
    }

    /// <summary>
    /// Ensure frames <paramref name="i0"/> and i0+1 are available: compact the
    /// already-consumed frames to the front of <see cref="_in"/> and pull fresh
    /// input. Returns false only when the source can no longer supply a full
    /// interpolation pair (starved), leaving <paramref name="i0"/> at 0.
    /// </summary>
    private bool Refill(ref int i0)
    {
        if (i0 > 0)
        {
            int keep = _inValid - i0;
            if (keep > 0) Array.Copy(_in, i0 * _channels, _in, 0, keep * _channels);
            _inValid = keep;
            _pos -= i0;
            i0 = 0;
        }

        while (_inValid < 2)
        {
            EnsureCapacity((_inValid + ChunkFrames) * _channels);
            int got = _source.Read(_in, _inValid * _channels, ChunkFrames * _channels);
            if (got < _channels) return false;   // starved (and never split a frame -> no spin)
            _inValid += got / _channels;
        }
        return true;
    }

    private void EnsureCapacity(int samples)
    {
        if (_in.Length >= samples) return;
        var grown = new float[Math.Max(samples, _in.Length * 2)];
        Array.Copy(_in, grown, _inValid * _channels);
        _in = grown;
    }
}
