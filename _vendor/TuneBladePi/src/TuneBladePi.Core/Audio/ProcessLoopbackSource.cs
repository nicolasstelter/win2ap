using NAudio.Wave;
using NAudio.Wave.SampleProviders;

namespace TuneBladePi.Core.Audio;

/// <summary>
/// Captures the audio of a single application (and its child processes) via the
/// Windows <em>process loopback</em> API and presents it as 44.1 kHz / 16-bit /
/// stereo PCM — the same <see cref="IAudioSource"/> contract the whole-system
/// <see cref="WasapiLoopbackSource"/> exposes, so the RTP sender is oblivious to
/// which one it is pulling from.
///
/// Pipeline: <see cref="ProcessLoopbackCapture"/> (push, already 44.1 kHz/16-bit/
/// stereo thanks to the engine's <c>AUTOCONVERTPCM</c>) -> BufferedWaveProvider ->
/// (resample only if a non-44100 target is requested) -> drift compensation ->
/// pulled out as S16 by <see cref="ReadPcm16"/>.
///
/// Because the capture is already stereo at the target rate, the downmix/resample
/// stages that <see cref="WasapiLoopbackSource"/> needs are absent here; only the
/// tail drift resampler is kept, to hold the ring buffer steady against the slow
/// crystal-vs-wall-clock drift (§2.3).
///
/// <para><b>Availability.</b> Per-application capture requires Windows 10 build
/// 20348 / Windows 11 or newer; <see cref="Start"/> rethrows the
/// <see cref="PlatformNotSupportedException"/> from the underlying capture on older
/// systems, which the session turns into a clean error state.</para>
/// </summary>
public sealed class ProcessLoopbackSource : IAudioSource
{
    private readonly int _targetRate;
    private readonly uint _processId;
    private readonly object _gate = new();

    private ProcessLoopbackCapture? _capture;
    private BufferedWaveProvider? _buffer;
    private ISampleProvider? _pipeline;   // resampled (if needed), drift-compensated, stereo, float
    private float[] _scratch = [];
    private volatile bool _running;

    // ---- Clock-drift compensation (§2.3) — see WasapiLoopbackSource for the rationale.
    private const double DriftTargetMs = 150;
    private DriftResampler? _drift;
    private readonly System.Diagnostics.Stopwatch _diag = System.Diagnostics.Stopwatch.StartNew();
    private long _lastDiagMs;

    public int SampleRate => _targetRate;
    public int Channels => 2;

    /// <summary>Current capture ring-buffer depth in milliseconds (diagnostics).</summary>
    public double BufferedMilliseconds => _buffer?.BufferedDuration.TotalMilliseconds ?? 0;

    /// <summary>Current drift-compensation resample factor (~1.0; diagnostics).</summary>
    public double DriftRatio => _drift?.CurrentRatio ?? 1.0;

    /// <summary>Optional diagnostics (capture started/ended, drift, …).</summary>
    public event Action<string>? Log;

    /// <param name="processId">PID of the application whose audio to capture.</param>
    /// <param name="targetSampleRate">Output sample rate (RAOP uses 44100).</param>
    public ProcessLoopbackSource(uint processId, int targetSampleRate = 44100)
    {
        _processId = processId;
        _targetRate = targetSampleRate;
    }

    public void Start()
    {
        lock (_gate)
        {
            if (_running) return;

            var capture = new ProcessLoopbackCapture(_processId);
            capture.Log += m => Log?.Invoke(m);

            // A generous ring buffer (~2 s) so brief scheduling hiccups in the pull
            // loop don't drop capture data; discard-on-overflow never blocks the
            // capture thread.
            var buffer = new BufferedWaveProvider(capture.WaveFormat)
            {
                BufferDuration = TimeSpan.FromSeconds(2),
                DiscardOnBufferOverflow = true,
            };

            // Capture is already 44.1 kHz / stereo, so we only need a resample stage
            // in the unlikely case a different target rate is ever requested.
            ISampleProvider sample = buffer.ToSampleProvider();
            if (sample.WaveFormat.SampleRate != _targetRate)
                sample = new WdlResamplingSampleProvider(sample, _targetRate);

            // Tail stage: nudge the rate ≤±0.3% to hold the ring buffer near target.
            _drift = new DriftResampler(sample, () => buffer.BufferedDuration.TotalMilliseconds, DriftTargetMs);

            // Publish the ring buffer and wire the callback before starting: the pump
            // can raise DataAvailable the instant Start() returns, and we want those
            // first packets kept. _pipeline/_running stay gated until we're fully live,
            // so ReadPcm16 yields silence until then.
            _buffer = buffer;
            capture.DataAvailable += OnDataAvailable;

            try
            {
                capture.Start();   // throws (and surfaces to the session) on failure / unsupported OS
            }
            catch
            {
                capture.DataAvailable -= OnDataAvailable;
                capture.Dispose();
                _buffer = null;
                _drift = null;
                throw;
            }

            _capture = capture;
            _pipeline = _drift;
            _running = true;
        }
    }

    private void OnDataAvailable(object? sender, WaveInEventArgs e)
    {
        // Push captured bytes into the ring buffer; the pull side resamples/drifts.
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

        int got = pipeline.Read(_scratch, 0, count);   // 0 when the app is silent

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
    /// while drift compensation is actually nudging the rate (a healthy session
    /// pinned at 1.0× stays quiet).
    /// </summary>
    private void MaybeLogDrift()
    {
        long now = _diag.ElapsedMilliseconds;
        if (now - _lastDiagMs < 15_000) return;
        _lastDiagMs = now;

        double ratio = _drift?.CurrentRatio ?? 1.0;
        if (Math.Abs(ratio - 1.0) <= 1e-5) return;
        Log?.Invoke($"clock drift: buffer {BufferedMilliseconds:F0} ms, resampling {ratio:F4}×");
    }

    public void Stop()
    {
        lock (_gate)
        {
            _running = false;
            if (_capture is not null)
            {
                _capture.DataAvailable -= OnDataAvailable;
                try { _capture.Stop(); } catch { /* best-effort */ }
                _capture.Dispose();
                _capture = null;
            }
            _buffer = null;
            _pipeline = null;
            _drift = null;
        }
    }

    public void Dispose() => Stop();
}
