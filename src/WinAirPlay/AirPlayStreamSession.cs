using System.Diagnostics;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Threading.Channels;
using NAudio.CoreAudioApi;
using TuneBladePi.Core.Audio;
using TuneBladePi.Core.Discovery;

namespace WinAirPlay;

internal sealed class AppSettings
{
    public string? LastReceiverHost { get; set; }
    public int LastReceiverPort { get; set; } = 7000;
    public string? LastReceiverName { get; set; }
    public bool MuteLocalSpeakers { get; set; }

    /// <summary>WASAPI render endpoint id to capture, or null for the system default.</summary>
    public string? RenderDeviceId { get; set; }

    /// <summary>
    /// Route all PC audio through a virtual cable output (VB-Audio CABLE Input) while streaming.
    /// </summary>
    public bool UseVirtualOutput { get; set; } = true;

    /// <summary>balanced | fidelity | stable</summary>
    public string StreamingQualityPreset { get; set; } = "balanced";

    /// <summary>Playback scheduling lead in milliseconds (30–500).</summary>
    public int PlaybackDelayMs { get; set; } = StreamingProfileResolver.DefaultDelayMs;

    /// <summary>Last successful user choice for sign-in launch (effective state: registry Run value).</summary>
    public bool StartWithWindows { get; set; }

    /// <summary>Show a taskbar button (in addition to the notification-area tray icon).</summary>
    public bool ShowInTaskbar { get; set; }

    public static AppSettings Load()
    {
        try
        {
            var path = AppPaths.SettingsFile;
            if (!File.Exists(path))
                return new AppSettings();
            var settings = JsonSerializer.Deserialize<AppSettings>(File.ReadAllText(path), JsonOptions) ?? new AppSettings();
            settings.NormalizeStreamingPreferences();
            return settings;
        }
        catch
        {
            return new AppSettings();
        }
    }

    internal void NormalizeStreamingPreferences()
    {
        if (!StreamingProfileResolver.IsValidPreset(StreamingQualityPreset))
            StreamingQualityPreset = "balanced";
        if (!StreamingProfileResolver.IsValidDelay(PlaybackDelayMs))
            PlaybackDelayMs = StreamingProfileResolver.DefaultDelayMs;
    }

    public void Save()
    {
        var path = AppPaths.SettingsFile;
        Directory.CreateDirectory(Path.GetDirectoryName(path)!);
        File.WriteAllText(path, JsonSerializer.Serialize(this, JsonOptions));
    }

    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        WriteIndented = true,
        PropertyNameCaseInsensitive = true,
    };

    internal void CopyFrom(AppSettings other)
    {
        LastReceiverHost = other.LastReceiverHost;
        LastReceiverPort = other.LastReceiverPort;
        LastReceiverName = other.LastReceiverName;
        MuteLocalSpeakers = other.MuteLocalSpeakers;
        RenderDeviceId = other.RenderDeviceId;
        UseVirtualOutput = other.UseVirtualOutput;
        StreamingQualityPreset = other.StreamingQualityPreset;
        PlaybackDelayMs = other.PlaybackDelayMs;
        StartWithWindows = other.StartWithWindows;
        ShowInTaskbar = other.ShowInTaskbar;
    }
}

internal enum StreamPhase
{
    Idle,
    Pairing,
    Streaming,
    Stopping,
    Error,
}

internal sealed class AirPlayStreamSession : IAsyncDisposable
{
    private const int PcmFrameBytes = 352 * 2 * 2;
    private const int PcmQueueCapacity = 512;
    private const int PcmWriteBatchFrames = 8;

    private Process? _node;
    private Process? _capture;
    private CancellationTokenSource? _cts;
    private string? _txtFile;
    private bool _localMuted;
    private MMDevice? _mutedDevice;
    private Channel<byte[]>? _audioQueue;
    private string? _savedDefaultRenderId;
    private string? _sessionId;
    private DateTimeOffset? _streamingSince;
    private int _healthPcm;
    private int _healthRtp;
    private int _healthRecovered;
    private int _healthDisconnect;
    private int _healthTvPause;

    public StreamPhase Phase { get; private set; } = StreamPhase.Idle;
    public string? ReceiverName { get; private set; }
    public string? ReceiverHost { get; private set; }

    public event Action<string>? LogLine;
    public event Action<StreamPhase>? PhaseChanged;
    public event Action<string>? NeedPin;

    public bool IsActive => Phase is StreamPhase.Pairing or StreamPhase.Streaming;

    public EffectiveStreamProfile? ActiveProfile { get; private set; }

    public async Task StartAsync(
        string host,
        int port,
        string? pin,
        string name,
        bool muteLocal,
        bool useVirtualOutput,
        string? renderDeviceId,
        CancellationToken externalCt,
        AppSettings? settings = null,
        StreamProfileOverrides? profileOverrides = null)
    {
        if (IsActive)
            throw new InvalidOperationException("Already streaming.");

        if (!AppPaths.TryResolveStreamPaths(out var root, out var nodeScript, out var captureExe))
            throw new FileNotFoundException(
                "Missing airplay-send.js, win2ap-capture.exe, or node_modules. " +
                "Run from publish-fix4 or install npm dependencies in the repo.");

        var nodeExe = AppPaths.ResolveNodeExe();
        var appSettings = settings ?? AppSettings.Load();
        var profile = StreamingProfileResolver.Resolve(appSettings, profileOverrides);
        ActiveProfile = profile;
        _sessionId = Guid.NewGuid().ToString("N")[..8];
        _healthPcm = _healthRtp = _healthRecovered = _healthDisconnect = _healthTvPause = 0;
        _streamingSince = null;
        LogToFile($"--- session start {DateTime.Now:O} id={_sessionId} ---");
        LogToFile($"node={nodeExe} script={nodeScript} root={root}");
        LogToFile(profile.SummaryLine);

        ReceiverHost = host;
        ReceiverName = name;
        SetPhase(StreamPhase.Pairing);

        _cts = CancellationTokenSource.CreateLinkedTokenSource(externalCt);
        var ct = _cts.Token;

        var txt = await ResolveTxtAsync(host, port, ct);
        if (txt.Count == 0)
            Log("Warning: no mDNS TXT records — discovery may have failed.");

        _txtFile = Path.Combine(Path.GetTempPath(), $"win2ap-txt-{Guid.NewGuid():N}.json");
        await File.WriteAllTextAsync(_txtFile, JsonSerializer.Serialize(txt), ct);

        _audioQueue = Channel.CreateBounded<byte[]>(new BoundedChannelOptions(PcmQueueCapacity)
        {
            FullMode = BoundedChannelFullMode.Wait,
            SingleReader = true,
            SingleWriter = true,
        });

        var pinPort = GetFreeTcpPort();
        var pcmPort = GetFreeTcpPort();
        var pcmReady = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
        var readySignal = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
        var pinRequested = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);

        var pinArg = pin is not null ? $" --pin \"{pin}\"" : "";
        var nodeArgs = $"\"{nodeScript}\" {host} {port}{pinArg} --name \"{name}\" --txt-file \"{_txtFile}\"";

        _node = new Process
        {
            StartInfo = new ProcessStartInfo
            {
                FileName = nodeExe,
                Arguments = nodeArgs,
                WorkingDirectory = root,
                UseShellExecute = false,
                RedirectStandardError = true,
                CreateNoWindow = true,
            },
            EnableRaisingEvents = true,
        };
        Directory.CreateDirectory(AppPaths.PairingsDir);
        _node.StartInfo.Environment["WIN2AP_PAIRING_DIR"] = AppPaths.PairingsDir;
        _node.StartInfo.Environment["WIN2AP_PIN_PORT"] = pinPort.ToString();
        _node.StartInfo.Environment["WIN2AP_PCM_PORT"] = pcmPort.ToString();
        _node.StartInfo.Environment["WIN2AP_PREBUFFER_FRAMES"] = profile.PrebufferFrames.ToString();
        _node.StartInfo.Environment["WIN2AP_LATENCY_MS"] = profile.PlaybackDelayMs.ToString();
        _node.StartInfo.Environment["WIN2AP_LATENCY_FRAMES"] = profile.LatencyFrames.ToString();
        _node.StartInfo.Environment["WIN2AP_RTP_BUFFER_PACKETS"] = profile.RtpBufferPackets.ToString();
        _node.StartInfo.Environment["WIN2AP_STREAMING_PRESET"] = profile.QualityPreset;
        _node.StartInfo.Environment["WIN2AP_STABILITY_ADAPT"] =
            profile.QualityPreset.Equals("fidelity", StringComparison.OrdinalIgnoreCase) ? "0" : "1";
        _node.StartInfo.Environment["WIN2AP_MAX_LATENCY_FRAMES"] =
            StreamingProfileResolver.DelayMsToLatencyFrames(StreamingProfileResolver.MaxDelayMs).ToString();
        _node.StartInfo.Environment["WIN2AP_DEBUG"] = "1";
        _node.StartInfo.Environment["NODE_NO_READLINE"] = "1";

        _node.ErrorDataReceived += (_, e) =>
        {
            if (e.Data is null) return;
            LogToFile(e.Data);
            TrackHealthLine(e.Data);
            if (ShouldShowInTray(e.Data))
                Log(e.Data);
            if (e.Data.Contains("PCM_READY", StringComparison.Ordinal))
                pcmReady.TrySetResult(true);
            if (e.Data.Contains("NEED_PIN", StringComparison.Ordinal))
                pinRequested.TrySetResult(true);
            if (IsAirPlayReadyLine(e.Data))
                readySignal.TrySetResult(true);
            if (e.Data.Contains("pair_failed", StringComparison.Ordinal) ||
                e.Data.Contains("episode=give_up", StringComparison.Ordinal))
            {
                Log("AirPlay session ended — pairing failed or too many reconnect attempts.");
                SetPhase(StreamPhase.Error);
                _cts?.Cancel();
            }
            else if (e.Data.Contains("episode=rtsp_retry", StringComparison.Ordinal))
            {
                Log("Rejoining AirPlay control link…");
            }
            else if (e.Data.Contains("episode=tv_pause", StringComparison.Ordinal))
            {
                Log("Apple TV paused playback — resuming…");
            }
            else if (e.Data.Contains("episode=reconnecting", StringComparison.Ordinal))
            {
                Log("AirPlay link lost — reconnecting…");
            }
            else if (e.Data.Contains("episode=stability_tier", StringComparison.Ordinal))
            {
                var detail = e.Data.Contains("detail=", StringComparison.Ordinal)
                    ? e.Data[(e.Data.IndexOf("detail=", StringComparison.Ordinal) + 7)..].Trim()
                    : e.Data;
                Log(detail.Contains("tier=2", StringComparison.Ordinal)
                    ? "Stability: maximum buffer boost active."
                    : "Stability: boosting buffers for link stress…");
            }
            else if (e.Data.Contains("episode=recovered", StringComparison.Ordinal) &&
                     e.Data.Contains("tv_pause_auto_resume", StringComparison.Ordinal))
            {
                Log("Playback resumed on TV.");
            }
            else if (e.Data.Contains("episode=recovered", StringComparison.Ordinal) &&
                     e.Data.Contains("reconnect", StringComparison.OrdinalIgnoreCase))
            {
                Log("AirPlay connection restored.");
            }
        };
        _node.Exited += (_, _) =>
        {
            if (Phase is StreamPhase.Streaming or StreamPhase.Pairing)
                SetPhase(StreamPhase.Idle);
        };

        if (!_node.Start())
            throw new InvalidOperationException("Failed to start AirPlay sender.");

        _node.BeginErrorReadLine();
        Log($"Connecting to {name} ({host}:{port})…");

        if (pin is null)
        {
            _ = Task.Run(async () =>
            {
                try
                {
                    using var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(90));
                    using var linked = CancellationTokenSource.CreateLinkedTokenSource(ct, timeout.Token);
                    await pinRequested.Task.WaitAsync(linked.Token);
                    NeedPin?.Invoke(name);
                }
                catch (OperationCanceledException) { /* pairing may already have pin */ }
            }, ct);
        }

        // Sender must open its PCM TCP server before we pipe audio (emits PCM_READY on stderr).
        try
        {
            using var pcmReadyTimeout = new CancellationTokenSource(TimeSpan.FromSeconds(15));
            using var pcmReadyLinked = CancellationTokenSource.CreateLinkedTokenSource(ct, pcmReadyTimeout.Token);
            await pcmReady.Task.WaitAsync(pcmReadyLinked.Token);
        }
        catch (OperationCanceledException) when (!ct.IsCancellationRequested)
        {
            throw new InvalidOperationException(
                "AirPlay sender did not become ready (missing PCM_READY). Rebuild win2ap from the repo root " +
                "(dotnet publish …) and ensure npm install completed.");
        }

        using var pairingTimeout = new CancellationTokenSource(TimeSpan.FromSeconds(120));
        using var readyLinked = CancellationTokenSource.CreateLinkedTokenSource(ct, pairingTimeout.Token);
        await readySignal.Task.WaitAsync(readyLinked.Token);

        var captureDeviceId = ResolveCaptureDeviceId(useVirtualOutput, renderDeviceId);
        Log("AirPlay paired — starting audio capture.");
        Log(DescribeCaptureSource(captureDeviceId));
        StartCaptureProcess(captureExe, captureDeviceId, ct);
        _ = PumpAudioToNodeAsync(pcmPort, ct);

        SetPhase(StreamPhase.Streaming);
        _streamingSince = DateTimeOffset.Now;
        Log("Streaming PC audio to Apple TV.");

        if (muteLocal)
        {
            Log("Note: muting PC speakers can silence the AirPlay stream on some PCs — leave unchecked if TV is quiet.");
            TryMuteLocalSpeakers();
        }

        try
        {
            await Task.Delay(Timeout.Infinite, ct);
        }
        catch (OperationCanceledException) { /* stop requested */ }
    }

    private void StartCaptureProcess(string captureExe, string? renderDeviceId, CancellationToken ct)
    {
        _capture = new Process
        {
            StartInfo = new ProcessStartInfo
            {
                FileName = captureExe,
                UseShellExecute = false,
                RedirectStandardOutput = true,
                RedirectStandardError = true,
                CreateNoWindow = true,
            },
            EnableRaisingEvents = true,
        };
        if (!string.IsNullOrWhiteSpace(renderDeviceId))
            _capture.StartInfo.Environment["WIN2AP_RENDER_DEVICE"] = renderDeviceId;
        _capture.ErrorDataReceived += (_, e) =>
        {
            if (e.Data is null) return;
            LogToFile(e.Data);
            if (e.Data.Contains("Capturing", StringComparison.Ordinal) ||
                e.Data.Contains("error", StringComparison.OrdinalIgnoreCase))
                Log(e.Data);
        };
        if (!_capture.Start())
            throw new InvalidOperationException("Failed to start audio capture.");
        _capture.BeginErrorReadLine();

        _ = Task.Run(async () =>
        {
            var stdout = _capture!.StandardOutput.BaseStream;
            var frame = new byte[PcmFrameBytes];
            try
            {
                while (!ct.IsCancellationRequested)
                {
                    var read = 0;
                    while (read < PcmFrameBytes)
                    {
                        var n = await stdout.ReadAsync(frame.AsMemory(read, PcmFrameBytes - read), ct);
                        if (n <= 0)
                            return;
                        read += n;
                    }

                    var copy = new byte[PcmFrameBytes];
                    Buffer.BlockCopy(frame, 0, copy, 0, PcmFrameBytes);
                    await _audioQueue!.Writer.WriteAsync(copy, ct);
                }
            }
            catch (OperationCanceledException) { }
            finally
            {
                _audioQueue?.Writer.TryComplete();
            }
        }, ct);
    }

    private async Task PumpAudioToNodeAsync(int pcmPort, CancellationToken ct)
    {
        if (_audioQueue is null)
            return;

        long framesPumped = 0;
        var batchBuffer = new byte[PcmFrameBytes * PcmWriteBatchFrames];
        var pcmRetries = 0;
        while (!ct.IsCancellationRequested)
        {
            try
            {
                using var client = new TcpClient();
                client.NoDelay = true;
                await client.ConnectAsync(IPAddress.Loopback, pcmPort, ct);
                await using var stream = client.GetStream();
                pcmRetries = 0;
                Log($"Connected PCM stream to sender (port {pcmPort}).");

                var batchLen = 0;
                await foreach (var frame in _audioQueue.Reader.ReadAllAsync(ct))
                {
                    Buffer.BlockCopy(frame, 0, batchBuffer, batchLen, PcmFrameBytes);
                    batchLen += PcmFrameBytes;
                    framesPumped++;
                    if (framesPumped == 1)
                        Log("Piping audio to AirPlay sender…");

                    if (batchLen < batchBuffer.Length)
                        continue;

                    await stream.WriteAsync(batchBuffer.AsMemory(0, batchLen), ct);
                    batchLen = 0;
                }

                if (batchLen > 0)
                    await stream.WriteAsync(batchBuffer.AsMemory(0, batchLen), ct);
                break;
            }
            catch (OperationCanceledException)
            {
                break;
            }
            catch (Exception ex) when (Phase is StreamPhase.Streaming && pcmRetries < 12)
            {
                pcmRetries++;
                Log($"PCM link interrupted ({ex.Message}) — retry {pcmRetries}/12…");
                await Task.Delay(TimeSpan.FromMilliseconds(500 * pcmRetries), ct);
            }
            catch (Exception ex)
            {
                Log($"PCM stream error: {ex.Message}");
                SetPhase(StreamPhase.Error);
                break;
            }
        }
    }

    public async Task SubmitPinAsync(string pin)
    {
        if (_node is null || string.IsNullOrWhiteSpace(pin))
            return;

        var port = int.TryParse(_node.StartInfo.Environment["WIN2AP_PIN_PORT"], out var p) ? p : 0;
        if (port <= 0)
            return;

        try
        {
            using var client = new TcpClient();
            await client.ConnectAsync(IPAddress.Loopback, port);
            var bytes = Encoding.UTF8.GetBytes(pin.Trim());
            await client.GetStream().WriteAsync(bytes);
            Log("Sent pairing code to sender.");
        }
        catch (Exception ex)
        {
            Log($"Could not send PIN: {ex.Message}");
        }
    }

    public async Task StopAsync()
    {
        if (Phase is StreamPhase.Idle or StreamPhase.Stopping)
            return;

        SetPhase(StreamPhase.Stopping);
        WriteSessionSummary();
        _cts?.Cancel();
        _audioQueue?.Writer.TryComplete();

        try { if (_capture is { HasExited: false }) _capture.Kill(true); } catch { }
        try { if (_node is { HasExited: false }) _node.Kill(true); } catch { }
        try
        {
            if (_capture is { HasExited: false })
            {
                using var capTimeout = new CancellationTokenSource(TimeSpan.FromSeconds(2));
                await _capture.WaitForExitAsync(capTimeout.Token);
            }
        }
        catch { /* best effort */ }
        try
        {
            if (_node is { HasExited: false })
            {
                using var nodeTimeout = new CancellationTokenSource(TimeSpan.FromSeconds(2));
                await _node.WaitForExitAsync(nodeTimeout.Token);
            }
        }
        catch { /* best effort */ }

        RestoreLocalSpeakers();
        RestoreDefaultRenderDevice();

        try { if (_txtFile is not null) File.Delete(_txtFile); } catch { }
        _txtFile = null;
        _node = null;
        _capture = null;
        _audioQueue = null;
        _streamingSince = null;
        _sessionId = null;
        SetPhase(StreamPhase.Idle);
        Log("Stopped.");
        await Task.CompletedTask;
    }

    private void TrackHealthLine(string line)
    {
        if (!line.StartsWith("[health]", StringComparison.Ordinal))
            return;

        if (line.Contains("episode=pcm_backpressure", StringComparison.Ordinal))
            _healthPcm++;
        else if (line.Contains("episode=rtp_backpressure", StringComparison.Ordinal))
            _healthRtp++;
        else if (line.Contains("episode=recovered", StringComparison.Ordinal))
            _healthRecovered++;
        else if (line.Contains("episode=disconnect", StringComparison.Ordinal))
            _healthDisconnect++;
        else if (line.Contains("episode=tv_pause", StringComparison.Ordinal))
            _healthTvPause++;
    }

    private void WriteSessionSummary()
    {
        var durationSec = _streamingSince is { } start
            ? (int)Math.Max(0, (DateTimeOffset.Now - start).TotalSeconds)
            : 0;
        var profile = ActiveProfile?.SummaryLine ?? "stream profile: (unknown)";
        LogToFile(
            $"session summary: duration={durationSec}s health_pcm={_healthPcm} health_rtp={_healthRtp} " +
            $"health_recovered={_healthRecovered} health_disconnect={_healthDisconnect} " +
            $"health_tv_pause={_healthTvPause} {profile}");
    }

    public async ValueTask DisposeAsync() => await StopAsync();

    public static void RequestFirewallRule(string host)
    {
        var script = AppPaths.FirewallScript;
        if (!File.Exists(script))
            throw new FileNotFoundException("Firewall script not found.", script);

        Process.Start(new ProcessStartInfo
        {
            FileName = "powershell.exe",
            Arguments = $"-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File \"{script}\" -ReceiverAddress {host}",
            UseShellExecute = true,
            Verb = "runas",
        });
    }

    private void SetPhase(StreamPhase phase)
    {
        Phase = phase;
        PhaseChanged?.Invoke(phase);
    }

    private void Log(string line) => LogLine?.Invoke(line);

    private static void LogToFile(string line)
    {
        try
        {
            var path = AppPaths.LogFile;
            Directory.CreateDirectory(Path.GetDirectoryName(path)!);
            File.AppendAllText(path, $"[{DateTime.Now:HH:mm:ss}] {line}{Environment.NewLine}");
        }
        catch { /* best effort */ }
    }

    private static bool IsAirPlayReadyLine(string line) =>
        string.Equals(line, "READY", StringComparison.Ordinal) ||
        line.Contains("Connected — streaming", StringComparison.Ordinal);

    private string? ResolveCaptureDeviceId(bool useVirtualOutput, string? renderDeviceId)
    {
        if (useVirtualOutput)
        {
            var cable = VirtualOutput.FindVirtualCable()
                ?? throw new InvalidOperationException(
                    "Virtual output device not found. Install VB-Audio Virtual Cable, then reboot or replug audio.");

            _savedDefaultRenderId = DefaultAudioDevice.GetDefaultRenderId();
            if (DefaultAudioDevice.TrySetDefaultRender(cable.Id, out var switchError))
                Log($"Windows output set to {cable.Name} — apps should play audio there.");
            else
                Log($"Warning: could not switch Windows output ({switchError}). Set “{cable.Name}” manually in Sound settings.");

            return cable.Id;
        }

        return string.IsNullOrWhiteSpace(renderDeviceId) ? null : renderDeviceId;
    }

    private void RestoreDefaultRenderDevice()
    {
        if (_savedDefaultRenderId is null)
            return;

        if (DefaultAudioDevice.TrySetDefaultRender(_savedDefaultRenderId, out var error))
            Log("Restored previous Windows output device.");
        else
            Log($"Warning: could not restore previous output device ({error}).");

        _savedDefaultRenderId = null;
    }

    private static string DescribeCaptureSource(string? renderDeviceId)
    {
        if (string.IsNullOrWhiteSpace(renderDeviceId))
            return "Capture source: Windows default output";

        var match = AudioDevices.ListRenderDevices().FirstOrDefault(d => d.Id == renderDeviceId);
        if (match is not null)
            return $"Capture source: {match.Name}";

        try
        {
            using var en = new MMDeviceEnumerator();
            using var d = en.GetDevice(renderDeviceId);
            return $"Capture source: {d.FriendlyName}";
        }
        catch
        {
            return "Capture source: saved output device";
        }
    }

    private static bool ShouldShowInTray(string line) =>
        (line.StartsWith("[health]", StringComparison.Ordinal) &&
         (line.Contains("episode=recovered", StringComparison.Ordinal) ||
          line.Contains("episode=reconnecting", StringComparison.Ordinal) ||
          line.Contains("episode=rtsp_retry", StringComparison.Ordinal) ||
          line.Contains("episode=tv_pause", StringComparison.Ordinal) ||
          line.Contains("episode=stability_tier", StringComparison.Ordinal) ||
          line.Contains("episode=disconnect", StringComparison.Ordinal) ||
          line.Contains("episode=give_up", StringComparison.Ordinal))) ||
        line.StartsWith("[stats]", StringComparison.Ordinal) ||
        line.StartsWith("[debug] audio packet send stats", StringComparison.Ordinal) ||
        line.Contains("pre-buffer ready", StringComparison.OrdinalIgnoreCase) ||
        line.Contains("PCM_READY", StringComparison.Ordinal) ||
        line.Contains("PCM client connected", StringComparison.Ordinal) ||
        line.Contains("First PCM chunk", StringComparison.Ordinal) ||
        line.Contains("NEED_PIN", StringComparison.Ordinal) ||
        line.Contains("pair_failed", StringComparison.Ordinal) ||
        line.StartsWith("[device]", StringComparison.Ordinal) ||
        line.StartsWith("[error]", StringComparison.Ordinal) ||
        IsAirPlayReadyLine(line) ||
        line.StartsWith("Using ", StringComparison.Ordinal) ||
        line.StartsWith("WARNING:", StringComparison.Ordinal) ||
        line.Contains("Pairing failed", StringComparison.Ordinal) ||
        line.Contains("Submitting pairing code", StringComparison.Ordinal) ||
        line.Contains("Using saved pairing", StringComparison.Ordinal) ||
        line.Contains("Using saved auth", StringComparison.Ordinal);

    private static int GetFreeTcpPort()
    {
        var listener = new TcpListener(IPAddress.Loopback, 0);
        listener.Start();
        var port = ((IPEndPoint)listener.LocalEndpoint).Port;
        listener.Stop();
        return port;
    }

    private static async Task<IReadOnlyList<string>> ResolveTxtAsync(string host, int port, CancellationToken ct)
    {
        var receivers = await RaopDiscovery.DiscoverAsync(TimeSpan.FromSeconds(4), ct);
        var match = receivers.FirstOrDefault(r =>
            r.Host.Equals(host, StringComparison.OrdinalIgnoreCase) && r.Port == port)
            ?? receivers.FirstOrDefault(r => r.Host.Equals(host, StringComparison.OrdinalIgnoreCase));
        return match?.Txt ?? Array.Empty<string>();
    }

    private void TryMuteLocalSpeakers()
    {
        try
        {
            using var enumerator = new MMDeviceEnumerator();
            _mutedDevice = enumerator.GetDefaultAudioEndpoint(DataFlow.Render, Role.Multimedia);
            _mutedDevice.AudioEndpointVolume.Mute = true;
            _localMuted = true;
            Log("Muted local speakers.");
        }
        catch (Exception ex)
        {
            Log($"Could not mute local speakers: {ex.Message}");
        }
    }

    private void RestoreLocalSpeakers()
    {
        if (!_localMuted || _mutedDevice is null)
            return;
        try
        {
            _mutedDevice.AudioEndpointVolume.Mute = false;
        }
        catch { /* best effort */ }
        finally
        {
            _localMuted = false;
            _mutedDevice.Dispose();
            _mutedDevice = null;
        }
    }
}
