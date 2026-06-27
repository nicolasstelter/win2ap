using System.Net;
using System.Net.Sockets;
using TuneBladePi.Core.Audio;
using TuneBladePi.Core.Common;
using TuneBladePi.Core.Configuration;
using TuneBladePi.Core.Metadata;
using TuneBladePi.Core.Rtp;
using TuneBladePi.Core.Rtsp;

namespace TuneBladePi.Core.AirPlay;

/// <summary>
/// The top-level façade that turns a <see cref="StreamSettings"/> into a live
/// audio stream to a shairport-sync receiver. It owns and sequences the three
/// modules:
///   1. RTSP handshake (<see cref="RtspClient"/>) — TCP
///   2. timing + control/sync responders (<see cref="TimingService"/>,
///      <see cref="ControlSyncService"/>) — UDP
///   3. the paced ALAC/RTP audio path (<see cref="RtpAudioSender"/>) fed by an
///      <see cref="IAudioSource"/>
///
/// Everything is best-effort and never throws into the UI: failures flip the
/// state to <see cref="AirPlayState.Error"/> with a message and tear down.
///
/// <para><b>Threading model (§8.3).</b> <see cref="ConnectAsync"/> and
/// <see cref="DisconnectAsync"/> are orchestrated from the owner (the view-model's UI
/// thread) and are not reentrant: <c>_gate</c> rejects a second concurrent connect and
/// the <see cref="State"/> machine sequences connect vs. teardown. Several background
/// workers then run concurrently — the paced audio thread, the timing/control UDP
/// responders, the watchdog and progress <see cref="System.Threading.Timer"/>s, and the
/// GSMTC media callback. They avoid tripping over a teardown by two rules: (1) snapshot
/// a module field (<c>_audioSender</c>, <c>_rtsp</c>, <c>_timing</c>, …) into a local and
/// null-check it before use — <see cref="DisconnectAsync"/> disposes-then-nulls — and
/// (2) touch the receiver only best-effort, with every send wrapped in try/catch. The
/// cross-thread <em>read</em> surface, <see cref="PeakLevels"/> and
/// <see cref="PacketsSent"/>, is lock-free (volatile floats / an interlocked long).
/// <c>_pauseGate</c> serialises pause/resume, <c>_metaGate</c> serialises metadata
/// pushes, and <see cref="State"/> is a plain enum whose writes are atomic (a stale read
/// only costs one wasted watchdog tick).</para>
/// </summary>
public sealed class AirPlaySession : IDisposable
{
    private readonly StreamSettings _settings;
    private readonly object _gate = new();

    private RtspClient? _rtsp;
    private TimingService? _timing;
    private ControlSyncService? _control;
    private RtpAudioSender? _audioSender;
    private IAudioSource? _source;

    private SystemMediaMonitor? _media;
    private System.Threading.Timer? _progressTimer;
    private TrackMetadata _lastPushedText = TrackMetadata.Empty;
    private byte[]? _lastPushedArtHash;
    private readonly SemaphoreSlim _metaGate = new(1, 1);

    private SystemVolumeController? _localMute;
    private System.Threading.Timer? _watchdog;
    private DateTime _streamStartedUtc;
    private DateTime _lastResumeUtc;
    private bool _firewallWarned;

    // Pause reconciliation. We only ever pause when the audio mix is actually
    // silent (so we never cut live sound), triggered by the active media app
    // reporting "paused" or — opt-in — by sustained silence.
    private readonly object _pauseGate = new();
    private volatile bool _mediaPaused;       // GSMTC: the active media session is paused
    private volatile bool _mediaHasSession;   // GSMTC: a real media session exists
    private DateTime _silentSinceUtc = DateTime.MinValue;

    /// <summary>VU peak (0..1) below which audio counts as "silent" for auto-pause.</summary>
    private const float SilenceThreshold = 0.004f;

    public AirPlayState State { get; private set; } = AirPlayState.Disconnected;

    public event EventHandler<AirPlayStateEventArgs>? StateChanged;
    public event Action<string>? Log;

    /// <summary>Raised when the forwarded "now playing" metadata changes (for the UI).</summary>
    public event Action<TrackMetadata>? MetadataChanged;

    /// <summary>
    /// Raised once when, shortly after going live, the receiver has sent no timing
    /// requests — the classic symptom of the Windows Firewall dropping inbound UDP.
    /// The UI uses this to surface a one-click "add firewall rule" banner.
    /// </summary>
    public event Action? FirewallLikelyBlocking;

    /// <summary>The track currently being advertised to the receiver.</summary>
    public TrackMetadata CurrentMetadata { get; private set; } = TrackMetadata.Empty;

    /// <summary>Per-channel peak levels (0..1) for a VU meter, or silence when idle.</summary>
    public (float Left, float Right) PeakLevels => _audioSender?.PeakLevels ?? (0f, 0f);

    /// <summary>Total audio packets sent in the current session.</summary>
    public long PacketsSent => _audioSender?.PacketsSent ?? 0;

    public AirPlaySession(StreamSettings settings) => _settings = settings;

    public async Task ConnectAsync(CancellationToken ct = default)
    {
        lock (_gate)
        {
            if (State is AirPlayState.Connecting or AirPlayState.Streaming) return;
        }
        SetState(AirPlayState.Connecting, $"Connexion à {_settings.ReceiverHost}:{_settings.RtspPort}…");

        try
        {
            // Accept an IP literal or a hostname (e.g. "raspberrypi.local").
            var host = await ResolveHostAsync(_settings.ReceiverHost, _settings.ConnectTimeoutSeconds, ct);

            // 1) RTSP control connection (also tells us our outbound local IP).
            _rtsp = new RtspClient(host.ToString(), _settings.RtspPort)
            {
                ConnectTimeout = TimeSpan.FromSeconds(Math.Max(1, _settings.ConnectTimeoutSeconds)),
            };
            await _rtsp.ConnectAsync(ct);
            Log?.Invoke($"TCP connected; local IP {_rtsp.LocalAddress}");

            // 2) Build the audio path up-front (not started yet) so the control
            //    service can read the RTP clock and keep a stable local port.
            //    Three flavours: a sine test tone, per-application capture (a chosen
            //    PID via the Windows process-loopback API), or the whole-system mix.
            if (_settings.UseTestTone)
            {
                _source = new TestToneSource(_settings.SampleRate);
            }
            else if (_settings.CaptureProcessId is uint capturePid)
            {
                var perApp = new ProcessLoopbackSource(capturePid, _settings.SampleRate);
                perApp.Log += m => Log?.Invoke(m);
                _source = perApp;
            }
            else
            {
                var loopback = new WasapiLoopbackSource(_settings.SampleRate, _settings.RenderDeviceId);
                loopback.Log += m => Log?.Invoke(m);
                _source = loopback;
            }

            _audioSender = new RtpAudioSender(
                _source, _settings.FramesPerPacket, _settings.SampleRate, _settings.Channels,
                ssrc: (uint)Random.Shared.Next());

            // 3) Stand up our UDP responders and bind their ports BEFORE SETUP,
            //    because those local ports are what we announce to the receiver.
            _timing = new TimingService();
            _timing.Log = m => Log?.Invoke(m);
            _timing.Start();
            _control = new ControlSyncService(_audioSender, _settings.LatencySamples);
            _control.Bind();
            Log?.Invoke($"Local ports — timing {_timing.LocalPort}, control {_control.LocalPort}");

            // 4) RTSP handshake.
            if (_settings.UseAuthSetup)
            {
                var auth = await _rtsp.AuthSetupAsync(ct);
                Log?.Invoke($"auth-setup → {auth.StatusCode} {auth.StatusText}");
                if (!auth.IsSuccess)
                    throw new InvalidOperationException($"auth-setup failed: {auth.StatusCode} {auth.StatusText}");
            }

            if (!_settings.SkipOptions)
            {
                var opt = await _rtsp.OptionsAsync(ct);
                if (!opt.IsSuccess && opt.StatusCode == 403)
                {
                    Log?.Invoke("OPTIONS forbidden — continuing without OPTIONS (Apple TV mode)");
                }
                else
                {
                    await Expect(Task.FromResult(opt), "OPTIONS");
                }
            }
            await Expect(_rtsp.AnnounceAsync(_settings.SampleRate, _settings.FramesPerPacket, ct), "ANNOUNCE");

            var setup = await Expect(
                _rtsp.SetupAsync(_control.LocalPort, _timing.LocalPort, ct), "SETUP");

            int audioPort = setup.TransportField("server_port")
                ?? throw new InvalidOperationException("SETUP response had no server_port.");
            int remoteControlPort = setup.TransportField("control_port") ?? audioPort + 1;
            Log?.Invoke($"Receiver ports — audio {audioPort}, control {remoteControlPort}");

            ushort startSeq = (ushort)Random.Shared.Next(0, ushort.MaxValue);
            uint startTimestamp = (uint)Random.Shared.Next();

            await Expect(_rtsp.RecordAsync(startSeq, startTimestamp, _settings.LatencySamples, ct), "RECORD");
            await Expect(_rtsp.SetVolumeAsync(_settings.VolumeDb, ct), "SET_PARAMETER(volume)");

            // 5) Go live.
            _source.Start();
            _audioSender.Start(host, audioPort, startSeq, startTimestamp);
            _control.Begin(host, remoteControlPort);

            // 6) Mute local speakers so the program isn't heard twice (PC + Pi).
            //    Loopback keeps capturing while the endpoint is muted.
            if (_settings.MuteLocalDuringStream && !_settings.UseTestTone)
            {
                _localMute = new SystemVolumeController();
                if (_localMute.MuteDefaultRender())
                    Log?.Invoke("Muted local speakers for the duration of the stream.");
            }

            SetState(AirPlayState.Streaming, _settings.UseTestTone
                ? "Diffusion d'une tonalité de test."
                : "Diffusion de l'audio système Windows.");

            // 7) Watch the receiver's timing requests: none → firewall; stalled → drop.
            //    The same tick reconciles pause/resume, so it runs a few times a
            //    second to keep resume snappy (minimal clipping when audio returns).
            _streamStartedUtc = _lastResumeUtc = DateTime.UtcNow;
            _firewallWarned = false;
            _mediaPaused = _mediaHasSession = false;
            _silentSinceUtc = DateTime.MinValue;
            _watchdog = new System.Threading.Timer(_ => WatchdogTick(), null,
                TimeSpan.FromMilliseconds(250), TimeSpan.FromMilliseconds(250));

            // 8) Start forwarding "now playing" metadata to the receiver.
            if (_settings.SendMetadata)
                await StartMetadataAsync();
        }
        catch (Exception ex)
        {
            Log?.Invoke($"Connect failed: {ex.Message}");   // raw detail stays in the log
            await DisconnectAsync();
            SetState(AirPlayState.Error, FriendlyError.Describe(ex, _settings.ReceiverHost, _settings.RtspPort));
        }
    }

    /// <summary>Resolve an IP literal or DNS hostname to a (preferably IPv4) address.</summary>
    private static async Task<IPAddress> ResolveHostAsync(string host, int timeoutSeconds, CancellationToken ct)
    {
        host = (host ?? "").Trim();
        if (host.Length == 0) throw new InvalidOperationException("No receiver host configured.");
        if (IPAddress.TryParse(host, out var literal)) return literal;

        using var cts = CancellationTokenSource.CreateLinkedTokenSource(ct);
        cts.CancelAfter(TimeSpan.FromSeconds(Math.Max(1, timeoutSeconds)));
        IPAddress[] addresses;
        try { addresses = await Dns.GetHostAddressesAsync(host, cts.Token); }
        catch (Exception ex) when (ex is SocketException or OperationCanceledException)
        {
            throw new InvalidOperationException($"Host not found: {host}");
        }

        return addresses.FirstOrDefault(a => a.AddressFamily == AddressFamily.InterNetwork)
            ?? addresses.FirstOrDefault()
            ?? throw new InvalidOperationException($"Host not found: {host}");
    }

    /// <summary>
    /// Runs a few times a second while streaming. Detects (a) "audio not flowing —
    /// firewall likely" when no timing request has ever arrived, and (b) a dead link
    /// when requests stop, triggering a clean drop so auto-reconnect can act; then
    /// (c) reconciles play/pause so the receiver mirrors what's actually audible.
    /// </summary>
    private void WatchdogTick()
    {
        var timing = _timing;
        var snd = _audioSender;
        if (timing is null || snd is null || State != AirPlayState.Streaming) return;

        double sinceStart = (DateTime.UtcNow - _streamStartedUtc).TotalSeconds;

        // (a) No timing request at all a few seconds in → almost always the firewall.
        if (!_firewallWarned && timing.RequestsReceived == 0 && sinceStart > 3)
        {
            _firewallWarned = true;
            Log?.Invoke("No timing requests from the receiver — Windows Firewall may be blocking inbound UDP.");
            FirewallLikelyBlocking?.Invoke();
        }

        // (b) We were receiving requests, then they stopped → the receiver is gone.
        //     Skip while paused and for a few seconds after a resume: the receiver
        //     may quiesce its timing during a flush, which would look like a drop.
        if (timing.RequestsReceived > 0 && !snd.IsPaused &&
            (DateTime.UtcNow - _lastResumeUtc).TotalSeconds > 5)
        {
            double idle = (DateTime.UtcNow - timing.LastRequestUtc).TotalSeconds;
            if (idle > 8)
            {
                Log?.Invoke($"Link lost — no timing requests for {idle:0}s.");
                _watchdog?.Dispose(); _watchdog = null;
                DropLinkAsync().SafeFireAndForget(ex => Log?.Invoke($"Drop link failed: {ex.Message}"));
                return;
            }
        }

        // (c) Pause/resume reconciliation.
        ReconcilePause(snd);
    }

    /// <summary>
    /// Decides whether the stream should currently be paused and applies it. We only
    /// ever pause when the audio mix is genuinely silent — so live sound is never cut
    /// — and the trigger is either the active media app being paused (instant) or, if
    /// enabled, audio staying silent past <c>SilenceTimeoutSeconds</c>.
    /// </summary>
    private void ReconcilePause(RtpAudioSender snd)
    {
        var (l, r) = snd.PeakLevels;
        bool audioSilent = Math.Max(l, r) < SilenceThreshold;

        // Track how long audio has been continuously silent (for the timeout path).
        if (audioSilent)
        {
            if (_silentSinceUtc == DateTime.MinValue) _silentSinceUtc = DateTime.UtcNow;
        }
        else _silentSinceUtc = DateTime.MinValue;

        bool wantPause = false;
        if (audioSilent)
        {
            bool mediaPause = _mediaHasSession && _mediaPaused;
            bool silenceTimeout = _settings.SilenceTimeoutSeconds > 0
                && _silentSinceUtc != DateTime.MinValue
                && (DateTime.UtcNow - _silentSinceUtc).TotalSeconds >= _settings.SilenceTimeoutSeconds;
            wantPause = mediaPause || silenceTimeout;
        }

        ApplyPauseState(wantPause);
    }

    /// <summary>
    /// Applies the desired pause state to the audio sender. Pausing flushes the
    /// receiver (its display shows "paused" and playback stops); resuming restarts
    /// the RTP flow. Thread-safe and idempotent.
    /// </summary>
    private void ApplyPauseState(bool wantPause)
    {
        lock (_pauseGate)
        {
            var snd = _audioSender;
            if (snd is null || _rtsp is null || State != AirPlayState.Streaming) return;
            if (wantPause == snd.IsPaused) return;

            if (wantPause)
            {
                snd.Pause();
                Log?.Invoke("Paused (no audio) — flushing the receiver.");
                SafeFlushAsync(snd.NextSequence, snd.CurrentTimestamp)
                    .SafeFireAndForget(ex => Log?.Invoke($"Flush failed: {ex.Message}"));
            }
            else
            {
                snd.Resume();
                _lastResumeUtc = DateTime.UtcNow;
                Log?.Invoke("Resumed playback.");
            }
        }
    }

    private async Task SafeFlushAsync(ushort seq, uint rtptime)
    {
        var rtsp = _rtsp;
        if (rtsp is null) return;
        try { await rtsp.FlushAsync(seq, rtptime); }
        catch (Exception ex) { Log?.Invoke($"Flush failed: {ex.Message}"); }
    }

    private async Task DropLinkAsync()
    {
        // Set Error first so DisconnectAsync won't also fire a Disconnected state
        // (which would make the UI's auto-reconnect trigger twice).
        SetState(AirPlayState.Error, "Connexion perdue.");
        await DisconnectAsync().ConfigureAwait(false);
    }

    // ---- Now-playing metadata forwarding ----------------------------------

    private async Task StartMetadataAsync()
    {
        _media = new SystemMediaMonitor();
        _media.Log += m => Log?.Invoke(m);
        _media.Changed += OnMediaChanged;
        await _media.StartAsync();
        // Re-send progress once a second so the receiver's progress bar tracks.
        _progressTimer = new System.Threading.Timer(
            _ => PushProgressAsync().SafeFireAndForget(ex => Log?.Invoke($"Progress push failed: {ex.Message}")),
            null, TimeSpan.FromSeconds(1), TimeSpan.FromSeconds(1));
        Log?.Invoke("Metadata forwarding enabled.");
    }

    private void OnMediaChanged(TrackMetadata m)
    {
        CurrentMetadata = m;
        MetadataChanged?.Invoke(m);

        // Record the active media session's play/pause for the pause reconciler,
        // which only acts once the audio is actually silent (so a paused background
        // app can't cut other live audio). The test tone ignores media state.
        if (_settings.UseTestTone)
        {
            _mediaHasSession = false;
            _mediaPaused = false;
        }
        else
        {
            _mediaHasSession = m.HasText;
            _mediaPaused = m.HasText && !m.IsPlaying;
        }

        PushMetadataAsync(m).SafeFireAndForget(ex => Log?.Invoke($"Metadata push failed: {ex.Message}"));
    }

    /// <summary>
    /// Manually advertise a track to the receiver (bypasses the system media
    /// monitor). Useful for a manual "now playing" override and for testing.
    /// </summary>
    public async Task PublishMetadataAsync(TrackMetadata m)
    {
        CurrentMetadata = m;
        MetadataChanged?.Invoke(m);
        await PushMetadataAsync(m);
    }

    private async Task PushMetadataAsync(TrackMetadata m)
    {
        if (_rtsp is null || State != AirPlayState.Streaming) return;
        await _metaGate.WaitAsync();
        try
        {
            if (!m.SameTextAs(_lastPushedText))
            {
                await _rtsp.SendMetadataAsync(m.Title, m.Artist, m.Album);
                _lastPushedText = m;
                Log?.Invoke($"Metadata → {m.Artist} – {m.Title}".Trim(' ', '–'));
            }

            if (m.Artwork is { Length: > 0 } art)
            {
                // Dedup by content hash so the same image arriving in a fresh array
                // (a re-fetch) isn't re-sent, then downscale/recompress before sending.
                byte[] hash = System.Security.Cryptography.SHA1.HashData(art);
                if (_lastPushedArtHash is null || !hash.AsSpan().SequenceEqual(_lastPushedArtHash))
                {
                    byte[] toSend = await ArtworkResizer.ShrinkAsync(art, _settings.MaxArtworkEdge);
                    string ct = LooksLikePng(toSend) ? "image/png" : "image/jpeg";
                    await _rtsp.SendArtworkAsync(toSend, ct);
                    _lastPushedArtHash = hash;
                    Log?.Invoke($"Cover art → {toSend.Length} bytes ({ct}, source {art.Length}).");
                }
            }

            await PushProgressAsync();
        }
        catch (Exception ex) { Log?.Invoke($"Metadata push failed: {ex.Message}"); }
        finally { _metaGate.Release(); }
    }

    private async Task PushProgressAsync()
    {
        var rtsp = _rtsp; var sender = _audioSender;
        if (rtsp is null || sender is null || State != AirPlayState.Streaming) return;

        var m = CurrentMetadata;
        if (m.Duration is not { } dur || dur <= TimeSpan.Zero) return;

        uint sr = (uint)_settings.SampleRate;
        uint cur = sender.CurrentTimestamp;
        uint posSamples = (uint)((m.Position ?? TimeSpan.Zero).TotalSeconds * sr);
        uint durSamples = (uint)(dur.TotalSeconds * sr);
        uint start = cur - posSamples;
        uint end = start + durSamples;

        try { await rtsp.SendProgressAsync(start, cur, end); }
        catch (Exception ex) { Log?.Invoke($"Progress push failed: {ex.Message}"); }
    }

    private static bool LooksLikePng(byte[] b) =>
        b.Length > 8 && b[0] == 0x89 && b[1] == 0x50 && b[2] == 0x4E && b[3] == 0x47;

    /// <summary>Live volume change while streaming (re-sends SET_PARAMETER).</summary>
    public async Task SetVolumeAsync(double db, CancellationToken ct = default)
    {
        _settings.VolumeDb = db;
        if (_rtsp is not null && State == AirPlayState.Streaming)
        {
            try { await _rtsp.SetVolumeAsync(db, ct); }
            catch (Exception ex) { Log?.Invoke($"Volume update failed: {ex.Message}"); }
        }
    }

    public async Task DisconnectAsync()
    {
        if (_timing is not null)
            Log?.Invoke($"timing stats — requests {_timing.RequestsReceived}, replies {_timing.RepliesSent}");
        if (_control is not null)
            Log?.Invoke($"resend stats — audio packets retransmitted {_control.ResendsSent}");

        _watchdog?.Dispose(); _watchdog = null;

        // Restore the local speakers we muted while streaming.
        _localMute?.Restore(); _localMute = null;

        _progressTimer?.Dispose(); _progressTimer = null;
        if (_media is not null)
        {
            _media.Changed -= OnMediaChanged;
            await _media.DisposeAsync().ConfigureAwait(false);
            _media = null;
        }
        _lastPushedText = TrackMetadata.Empty;
        _lastPushedArtHash = null;
        CurrentMetadata = TrackMetadata.Empty;

        _audioSender?.Dispose(); _audioSender = null;
        _control?.Dispose(); _control = null;
        _timing?.Dispose(); _timing = null;
        _source?.Dispose(); _source = null;

        if (_rtsp is not null)
        {
            try { await _rtsp.TeardownAsync().ConfigureAwait(false); } catch { /* receiver may already be gone */ }
            _rtsp.Dispose();
            _rtsp = null;
        }

        if (State != AirPlayState.Error)
            SetState(AirPlayState.Disconnected, "Déconnecté.");
    }

    private async Task<RtspResponse> Expect(Task<RtspResponse> call, string label)
    {
        var resp = await call;
        Log?.Invoke($"{label} → {resp.StatusCode} {resp.StatusText}".TrimEnd());
        if (!resp.IsSuccess)
            throw new InvalidOperationException($"{label} failed: {resp.StatusCode} {resp.StatusText}");
        return resp;
    }

    private void SetState(AirPlayState state, string? message)
    {
        State = state;
        StateChanged?.Invoke(this, new AirPlayStateEventArgs(state, message));
    }

    public void Dispose()
    {
        // Best-effort synchronous teardown. Run on the thread pool (which carries no
        // captured SynchronizationContext) so calling Dispose() from the WPF UI thread
        // can never deadlock against the awaits inside DisconnectAsync.
        try { Task.Run(() => DisconnectAsync()).GetAwaiter().GetResult(); }
        catch { /* already torn down or the receiver is gone */ }
    }
}
