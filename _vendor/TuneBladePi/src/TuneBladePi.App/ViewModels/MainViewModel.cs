using System.Collections.ObjectModel;
using System.ComponentModel;
using System.ComponentModel.DataAnnotations;
using System.IO;
using System.Reflection;
using System.Windows;
using System.Windows.Data;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using TuneBladePi.App.Services;
using TuneBladePi.Core.AirPlay;
using TuneBladePi.Core.Audio;
using TuneBladePi.Core.Common;
using TuneBladePi.Core.Configuration;
using TuneBladePi.Core.Discovery;
using TuneBladePi.Core.Metadata;

namespace TuneBladePi.App.ViewModels;

/// <summary>
/// Drives the whole window: exposes every <see cref="StreamSettings"/> field as
/// a bindable property, owns the <see cref="AirPlaySession"/> lifecycle, surfaces
/// live now-playing metadata + VU levels, and marshals callbacks onto the UI
/// thread.
///
/// <para><b>Threading model (§8.3).</b> The view-model is single-threaded by design:
/// every mutable field and observable property is read and written <em>only</em> on
/// the WPF dispatcher (UI) thread.</para>
/// <list type="bullet">
/// <item><description><b>Session lifecycle.</b> <c>_session</c> is created in
///   <see cref="ConnectInternalAsync"/> and cleared in <see cref="OnStateChanged"/> —
///   both on the UI thread — so the check-create / check-null sequences need no lock.</description></item>
/// <item><description><b>Session callbacks.</b> The session raises StateChanged / Log /
///   MetadataChanged / FirewallLikelyBlocking from background threads; each handler hops
///   back through <c>_dispatcher</c> before touching any VM state.</description></item>
/// <item><description><b>Live counters.</b> <see cref="OnUiTick"/> reads the session's
///   <see cref="AirPlaySession.PeakLevels"/> and <see cref="AirPlaySession.PacketsSent"/>
///   directly. That is safe because those are the session's lock-free cross-thread
///   surface (volatile floats / an interlocked long) and the tick itself runs on the UI
///   thread.</description></item>
/// <item><description><b>Reconnect reentrancy.</b> A manual Connect cancels any pending
///   reconnect loop first; the loop only re-enters <see cref="ConnectInternalAsync"/>
///   while <c>_session</c> is null, and <see cref="StartReconnectLoop"/> is guarded by
///   <see cref="IsReconnecting"/> — so at most one connect attempt is ever in flight.</description></item>
/// </list>
/// </summary>
public sealed partial class MainViewModel : ObservableValidator
{
    private readonly Dispatcher _dispatcher = Dispatcher.CurrentDispatcher;
    private readonly StreamSettings _settings;
    private readonly DispatcherTimer _uiTimer;

    // UI-thread-confined: only ever assigned/cleared on the dispatcher (see the
    // class-level threading note). Background code reads the session's own lock-free
    // surface (PeakLevels / PacketsSent), never this field.
    private AirPlaySession? _session;

    private bool _userWantsConnection;
    private CancellationTokenSource? _reconnectCts;
    private bool _loadingDevices;   // suppresses persistence while restoring the saved output
    private bool _loadingSessions;  // ditto, while restoring the saved capture source

    // ---- Receiver discovery (mDNS) -----------------------------------------
    public ObservableCollection<RaopReceiver> DiscoveredReceivers { get; } = [];
    [ObservableProperty] private RaopReceiver? _selectedReceiver;

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(ScanCommand))]
    private bool _isScanning;

    // ---- Connection settings (bound to the settings panel) -----------------
    // The host/port/latency/silence fields are validated as you type
    // (INotifyDataErrorInfo): an invalid value shows a red border + message and
    // disables Connect (see CanConnect/CanToggle, which gate on HasErrors).
    [ObservableProperty]
    [NotifyDataErrorInfo]
    [NotifyCanExecuteChangedFor(nameof(ConnectCommand))]
    [NotifyCanExecuteChangedFor(nameof(ToggleConnectionCommand))]
    [CustomValidation(typeof(MainViewModel), nameof(ValidateHost))]
    private string _receiverHost;

    [ObservableProperty]
    [NotifyDataErrorInfo]
    [NotifyCanExecuteChangedFor(nameof(ConnectCommand))]
    [NotifyCanExecuteChangedFor(nameof(ToggleConnectionCommand))]
    [Range(1, 65535, ErrorMessage = "Le port doit être compris entre 1 et 65535.")]
    private int _rtspPort;

    [ObservableProperty] private string _senderName;

    [ObservableProperty]
    [NotifyDataErrorInfo]
    [NotifyCanExecuteChangedFor(nameof(ConnectCommand))]
    [NotifyCanExecuteChangedFor(nameof(ToggleConnectionCommand))]
    [Range(50, 10000, ErrorMessage = "La latence doit être comprise entre 50 et 10000 ms.")]
    private int _latencyMs;

    [ObservableProperty] private bool _useTestTone;
    [ObservableProperty] private bool _autoReconnect;
    [ObservableProperty] private bool _sendMetadata;
    [ObservableProperty] private bool _muteLocalDuringStream;

    [ObservableProperty]
    [NotifyDataErrorInfo]
    [NotifyCanExecuteChangedFor(nameof(ConnectCommand))]
    [NotifyCanExecuteChangedFor(nameof(ToggleConnectionCommand))]
    [Range(0, 86400, ErrorMessage = "La pause après silence doit être comprise entre 0 et 86400 s.")]
    private int _silenceTimeoutSeconds;

    // ---- Output capture device (which Windows endpoint we stream) ----------
    public ObservableCollection<RenderDevice> RenderDevices { get; } = [];
    [ObservableProperty] private RenderDevice? _selectedRenderDevice;

    // ---- Capture source (whole system, or one application's audio) ----------
    public ObservableCollection<AudioSession> CaptureSources { get; } = [];
    [ObservableProperty] private AudioSession? _selectedCaptureSource;

    /// <summary>True when this OS supports per-application capture (gates the picker hint).</summary>
    public bool CanCapturePerApp => AudioSessions.IsPerAppCaptureSupported;

    // ---- Startup & tray behaviour ------------------------------------------
    [ObservableProperty] private bool _autoConnectOnStartup;
    [ObservableProperty] private bool _startMinimized;
    [ObservableProperty] private bool _minimizeToTray;
    [ObservableProperty] private bool _startWithWindows;

    // ---- Appearance (§7.5) -------------------------------------------------
    /// <summary>Selected UI theme key ("Dark"/"Light"/"System"); applied + persisted on change.</summary>
    [ObservableProperty] private string _selectedTheme;

    /// <summary>Theme choices for the appearance picker (French labels, canonical keys).</summary>
    public IReadOnlyList<ThemeOption> ThemeOptions { get; } =
    [
        new(ThemeService.Dark, "Sombre"),
        new(ThemeService.Light, "Clair"),
        new(ThemeService.System, "Système"),
    ];

    /// <summary>
    /// Raised when the user picks a theme. The window subscribes and calls
    /// <see cref="ThemeService.Apply"/> — it owns the Window handle that "System"
    /// needs to watch the OS for live light/dark switches.
    /// </summary>
    public event Action<string>? ThemeChangeRequested;

    // ---- Firewall hint banner ---------------------------------------------
    [ObservableProperty] private bool _showFirewallBanner;

    // ---- Live state --------------------------------------------------------
    [ObservableProperty] private double _volumeDb;
    [ObservableProperty] private string _statusText = "Déconnecté.";
    [ObservableProperty] private bool _isMuted;

    [ObservableProperty] private string _trackTitle = "";
    [ObservableProperty] private string _trackArtist = "";
    [ObservableProperty] private string _trackAlbum = "";
    [ObservableProperty] private string _trackSource = "";
    [ObservableProperty] private ImageSource? _artwork;
    [ObservableProperty] private bool _hasArtwork;
    [ObservableProperty] private bool _hasTrack;

    [ObservableProperty] private double _peakLeft;
    [ObservableProperty] private double _peakRight;
    // Slowly-falling peak-hold markers for the VU meter (§7.3), updated each UI tick.
    [ObservableProperty] private double _peakHoldLeft;
    [ObservableProperty] private double _peakHoldRight;
    [ObservableProperty] private string _statsText = "";

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(ConnectCommand))]
    [NotifyCanExecuteChangedFor(nameof(DisconnectCommand))]
    [NotifyCanExecuteChangedFor(nameof(ToggleConnectionCommand))]
    [NotifyCanExecuteChangedFor(nameof(TestConnectionCommand))]
    private bool _isBusy;

    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(ConnectCommand))]
    [NotifyCanExecuteChangedFor(nameof(DisconnectCommand))]
    [NotifyCanExecuteChangedFor(nameof(ToggleConnectionCommand))]
    private bool _isConnected;

    /// <summary>True while a "test connection" probe is in flight.</summary>
    [ObservableProperty]
    [NotifyCanExecuteChangedFor(nameof(TestConnectionCommand))]
    private bool _isTestingConnection;

    // ---- Auto-reconnect state (bound to the reconnect banner) --------------
    [ObservableProperty] private bool _isReconnecting;
    [ObservableProperty] private int _reconnectAttempt;

    // ---- Activity log ------------------------------------------------------
    /// <summary>Backing store for every captured log line (capped at 200, oldest dropped).</summary>
    public ObservableCollection<LogEntry> LogLines { get; } = [];

    /// <summary>The list the UI binds to: <see cref="LogLines"/> filtered by <see cref="MinLogLevel"/>.</summary>
    public ICollectionView LogView { get; }

    /// <summary>Severity threshold for the log filter; lines below it are hidden.</summary>
    [ObservableProperty] private LogLevel _minLogLevel = LogLevel.Info;

    /// <summary>Options for the log filter combo (lowest-to-highest threshold).</summary>
    public IReadOnlyList<LogLevelOption> LogLevelFilters { get; } =
    [
        new(LogLevel.Info, "Tout"),
        new(LogLevel.Warning, "Avertissements +"),
        new(LogLevel.Error, "Erreurs"),
    ];

    /// <summary>dB labels for the volume scale, computed for the slider header.</summary>
    public string VolumeLabel => IsMuted ? "Muet" : $"{VolumeDb:0.0} dB";

    /// <summary>
    /// Product version shown on the "About" card (§9.4). Read from the assembly's
    /// informational version with the trailing "+gitsha" build metadata trimmed
    /// off, so the user sees a clean "1.0.0".
    /// </summary>
    public string AppVersion { get; } = ResolveAppVersion();

    private static string ResolveAppVersion()
    {
        var info = typeof(MainViewModel).Assembly
            .GetCustomAttribute<AssemblyInformationalVersionAttribute>()?.InformationalVersion;
        if (string.IsNullOrWhiteSpace(info))
            return "1.0.0";
        var plus = info.IndexOf('+');
        return plus >= 0 ? info[..plus] : info;
    }

    public MainViewModel()
    {
        _settings = SettingsStore.Load();
        _receiverHost = _settings.ReceiverHost;
        _rtspPort = _settings.RtspPort;
        _senderName = _settings.SenderName;
        _latencyMs = (int)Math.Round(1000.0 * _settings.LatencySamples / _settings.SampleRate);
        _useTestTone = _settings.UseTestTone;
        _autoReconnect = _settings.AutoReconnect;
        _sendMetadata = _settings.SendMetadata;
        _muteLocalDuringStream = _settings.MuteLocalDuringStream;
        _silenceTimeoutSeconds = _settings.SilenceTimeoutSeconds;
        _autoConnectOnStartup = _settings.AutoConnectOnStartup;
        _startMinimized = _settings.StartMinimized;
        _minimizeToTray = _settings.MinimizeToTray;
        _startWithWindows = StartupRegistration.IsEnabled();   // registry is the source of truth
        _volumeDb = _settings.VolumeDb;
        _selectedTheme = _settings.Theme;   // applied by the window on load (needs the Window handle)

        LoadRenderDevices();
        LoadAudioSessions();

        // The ListView binds to LogLines' default view; we attach a severity filter
        // to it so the level combo can hide Info/Warning lines without touching the store.
        LogView = CollectionViewSource.GetDefaultView(LogLines);
        LogView.Filter = o => o is LogEntry e && e.Level >= MinLogLevel;

        _uiTimer = new DispatcherTimer(DispatcherPriority.Render)
        {
            Interval = TimeSpan.FromMilliseconds(50),
        };
        _uiTimer.Tick += OnUiTick;

        // Seed the error state from the loaded settings so Connect is correctly
        // enabled/disabled before the user touches anything.
        ValidateAllProperties();
    }

    /// <summary>
    /// Validate the receiver address: accept any literal IPv4/IPv6 address or a
    /// syntactically valid host/DNS name. Wired up via <c>[CustomValidation]</c> on
    /// <see cref="ReceiverHost"/> to drive the inline error and gate Connect.
    /// </summary>
    public static ValidationResult? ValidateHost(string? host, ValidationContext context)
    {
        if (string.IsNullOrWhiteSpace(host))
            return new ValidationResult("Saisissez l'adresse IP ou le nom du Raspberry Pi.");
        return HostValidation.IsValidHostOrIp(host)
            ? ValidationResult.Success
            : new ValidationResult("Adresse IP ou nom d'hôte invalide.");
    }

    private bool CanConnect() => !IsConnected && !IsBusy && !HasErrors;
    private bool CanDisconnect() => IsConnected && !IsBusy;

    [RelayCommand(CanExecute = nameof(CanConnect))]
    private async Task ConnectAsync()
    {
        _userWantsConnection = true;
        CancelReconnectLoop();      // a manual connect supersedes any pending retry
        ReconnectAttempt = 0;
        await ConnectInternalAsync();
    }

    private async Task ConnectInternalAsync()
    {
        // Reentrancy guard (UI-thread invariant): never stand up a second session over
        // a live one. Manual Connect is gated by CanConnect and the reconnect loop only
        // calls in while `_session is null`, so in practice this never trips — it just
        // makes the invariant enforceable if a future caller forgets it.
        if (_session is not null) return;

        PersistSettings();
        IsBusy = true;
        ShowFirewallBanner = false;

        _session = new AirPlaySession(_settings);
        _session.StateChanged += OnStateChanged;
        _session.Log += OnLog;
        _session.MetadataChanged += OnMetadataChanged;
        _session.FirewallLikelyBlocking += OnFirewallLikelyBlocking;

        _uiTimer.Start();
        await _session.ConnectAsync();
        IsBusy = false;
    }

    /// <summary>Persist + apply the newly-chosen theme (§7.5). The window does the apply.</summary>
    partial void OnSelectedThemeChanged(string value)
    {
        _settings.Theme = value;
        try { SettingsStore.Save(_settings); } catch { /* non-fatal */ }
        ThemeChangeRequested?.Invoke(value);
    }

    private void OnFirewallLikelyBlocking() =>
        _dispatcher.Invoke(() => ShowFirewallBanner = true);

    /// <summary>One-click fix for the inbound-UDP firewall block (elevates via UAC).</summary>
    [RelayCommand]
    private void AddFirewallRule()
    {
        try
        {
            FirewallHelper.AddInboundUdpRule(ReceiverHost.Trim());
            ShowFirewallBanner = false;
            OnLog("Firewall rule added. Reconnect to apply.");
        }
        catch (Exception ex)
        {
            OnLog($"Could not add firewall rule: {ex.Message}");
        }
    }

    private bool CanScan() => !IsScanning;

    /// <summary>Browse the LAN for AirPlay receivers and fill the device picker.</summary>
    [RelayCommand(CanExecute = nameof(CanScan))]
    private async Task ScanAsync()
    {
        IsScanning = true;
        try
        {
            OnLog("Scanning for AirPlay receivers…");
            var found = await RaopDiscovery.DiscoverAsync(TimeSpan.FromSeconds(3));

            DiscoveredReceivers.Clear();
            foreach (var r in found) DiscoveredReceivers.Add(r);

            OnLog(found.Count == 0 ? "No receivers found." : $"Found {found.Count} receiver(s).");
            // Pre-select the device matching the current host, if it answered.
            SelectedReceiver = DiscoveredReceivers.FirstOrDefault(r => r.Host == ReceiverHost.Trim());
        }
        catch (Exception ex) { OnLog($"Scan failed: {ex.Message}"); }
        finally { IsScanning = false; }
    }

    /// <summary>Picking a discovered device fills the host/port fields.</summary>
    partial void OnSelectedReceiverChanged(RaopReceiver? value)
    {
        if (value is null) return;
        ReceiverHost = value.Host;
        RtspPort = value.Port;
    }

    /// <summary>
    /// (Re)enumerate Windows render endpoints for the output picker and restore the
    /// saved selection. Guarded by <see cref="_loadingDevices"/> so restoring the
    /// selection never re-persists or clobbers a saved-but-currently-absent device.
    /// </summary>
    private void LoadRenderDevices()
    {
        _loadingDevices = true;
        try
        {
            RenderDevices.Clear();
            foreach (var d in AudioDevices.ListRenderDevices())
                RenderDevices.Add(d);

            string? saved = _settings.RenderDeviceId;
            SelectedRenderDevice =
                (string.IsNullOrEmpty(saved)
                    ? RenderDevices.FirstOrDefault(d => d.IsFollowDefault)
                    : RenderDevices.FirstOrDefault(d => d.Id == saved))
                ?? RenderDevices.FirstOrDefault();
        }
        finally { _loadingDevices = false; }
    }

    /// <summary>Re-scan available outputs (e.g. after plugging in headphones).</summary>
    [RelayCommand]
    private void RefreshRenderDevices() => LoadRenderDevices();

    /// <summary>
    /// Persist the chosen output endpoint. Empty/follow-default stores null so the
    /// session tracks the Windows default. Takes effect on the next connection.
    /// </summary>
    partial void OnSelectedRenderDeviceChanged(RenderDevice? value)
    {
        if (_loadingDevices) return;   // restoring the saved choice, not a user change
        _settings.RenderDeviceId = value is null || value.IsFollowDefault ? null : value.Id;
        try { SettingsStore.Save(_settings); } catch { /* non-fatal */ }
    }

    /// <summary>
    /// (Re)enumerate the apps currently playing audio for the capture-source picker and
    /// restore the saved selection. Guarded by <see cref="_loadingSessions"/> so restoring
    /// never re-persists or clobbers a saved-but-currently-absent app.
    /// </summary>
    private void LoadAudioSessions()
    {
        _loadingSessions = true;
        try
        {
            CaptureSources.Clear();
            foreach (var s in AudioSessions.ListAudioSessions())
                CaptureSources.Add(s);

            uint? saved = _settings.CaptureProcessId;
            SelectedCaptureSource =
                (saved is uint pid
                    ? CaptureSources.FirstOrDefault(s => s.ProcessId == pid)
                    : CaptureSources.FirstOrDefault(s => s.IsWholeSystem))
                ?? CaptureSources.FirstOrDefault();
        }
        finally { _loadingSessions = false; }
    }

    /// <summary>Re-scan the apps currently playing audio (e.g. after launching a player).</summary>
    [RelayCommand]
    private void RefreshCaptureSources() => LoadAudioSessions();

    /// <summary>
    /// Persist the chosen capture source. The whole-system sentinel stores null so the
    /// session captures the full mix; otherwise the app's PID. A saved app that has since
    /// closed simply falls back to whole-system on the next load. Takes effect on the
    /// next connection.
    /// </summary>
    partial void OnSelectedCaptureSourceChanged(AudioSession? value)
    {
        if (_loadingSessions) return;   // restoring the saved choice, not a user change
        _settings.CaptureProcessId = value is null || value.IsWholeSystem ? null : value.ProcessId;
        try { SettingsStore.Save(_settings); } catch { /* non-fatal */ }
    }

    [RelayCommand(CanExecute = nameof(CanDisconnect))]
    private async Task DisconnectAsync()
    {
        _userWantsConnection = false;
        CancelReconnectLoop();
        IsBusy = true;
        if (_session is not null)
            await _session.DisconnectAsync();
        IsBusy = false;
    }

    // Disconnect is always allowed; connecting is blocked while the form is invalid.
    private bool CanToggle() => !IsBusy && (IsConnected || !HasErrors);

    /// <summary>Single Connect/Disconnect button: act on whichever state we're in.</summary>
    [RelayCommand(CanExecute = nameof(CanToggle))]
    private async Task ToggleConnectionAsync()
    {
        if (IsConnected) await DisconnectAsync();
        else await ConnectAsync();
    }

    private bool CanTest() => !IsBusy && !IsTestingConnection;

    /// <summary>
    /// Probe the configured receiver (resolve host + open the RTSP TCP port) without
    /// streaming, and report a clear verdict in the status line and the log.
    /// </summary>
    [RelayCommand(CanExecute = nameof(CanTest))]
    private async Task TestConnectionAsync()
    {
        IsTestingConnection = true;
        try
        {
            string host = ReceiverHost.Trim();
            OnLog($"Testing {host}:{RtspPort}…");
            var result = await ConnectionTester.TestAsync(host, RtspPort, _settings.ConnectTimeoutSeconds);
            StatusText = result.Message;
            OnLog((result.Ok ? "Test OK: " : "Test failed: ") + result.Message);
        }
        catch (Exception ex) { OnLog($"Test error: {ex.Message}"); }
        finally { IsTestingConnection = false; }
    }

    /// <summary>Give up on the auto-reconnect loop (bound to the reconnect banner).</summary>
    [RelayCommand]
    private void CancelReconnect()
    {
        _userWantsConnection = false;
        CancelReconnectLoop();
        StatusText = "Reconnexion annulée.";
    }

    private void CancelReconnectLoop()
    {
        _reconnectCts?.Cancel();
        _reconnectCts = null;
        IsReconnecting = false;
    }

    /// <summary>
    /// Called from the window's Closing handler: stop auto-reconnect and tear the
    /// live session down cleanly (proper awaited disconnect, no sync-over-async
    /// block) so the receiver gets a real TEARDOWN before the process exits.
    /// </summary>
    public async Task ShutdownAsync()
    {
        _userWantsConnection = false;
        CancelReconnectLoop();
        _uiTimer.Stop();
        var session = _session;
        if (session is not null)
        {
            try { await session.DisconnectAsync(); }
            catch { /* receiver may already be gone */ }
        }
    }

    // ---- Tray / window plumbing --------------------------------------------

    /// <summary>Raised by the tray "Open" entry; the window subscribes to restore itself.</summary>
    public event Action? ShowWindowRequested;

    /// <summary>Raised by the tray "Quit" entry; the window subscribes to do a real exit.</summary>
    public event Action? ExitRequested;

    [RelayCommand]
    private void ShowWindow() => ShowWindowRequested?.Invoke();

    [RelayCommand]
    private void Exit() => ExitRequested?.Invoke();

    /// <summary>
    /// Called from the window's Loaded handler when "connect on startup" is enabled:
    /// take the same path as the Connect button (so auto-reconnect applies), but only
    /// when we're idle.
    /// </summary>
    public async Task ConnectOnStartupAsync()
    {
        if (!CanConnect()) return;
        await ConnectAsync();
    }

    // Startup/tray toggles take effect (and persist) the moment they change, not
    // only on the next connect — "start with Windows" also writes the Run key.
    partial void OnAutoConnectOnStartupChanged(bool value) => PersistSettings();
    partial void OnStartMinimizedChanged(bool value) => PersistSettings();
    partial void OnMinimizeToTrayChanged(bool value) => PersistSettings();

    partial void OnStartWithWindowsChanged(bool value)
    {
        if (!StartupRegistration.Set(value))
            OnLog("Could not update the Windows startup setting (registry locked?).");
        PersistSettings();
    }

    /// <summary>The dB actually sent to the receiver: −144 (mute) or the slider value.</summary>
    private double EffectiveVolumeDb => IsMuted ? -144.0 : VolumeDb;

    [RelayCommand]
    private void ToggleMute()
    {
        // Mute is independent of the slider position (the slider floors at −30 dB,
        // so writing −144 into VolumeDb would be coerced and lost). We keep the
        // slider value intact and just send the effective volume to the receiver.
        IsMuted = !IsMuted;
        ApplyVolume();
    }

    partial void OnVolumeDbChanged(double value)
    {
        _settings.VolumeDb = value;
        if (IsMuted) IsMuted = false;   // moving the slider unmutes
        OnPropertyChanged(nameof(VolumeLabel));
        ApplyVolume();
    }

    partial void OnIsMutedChanged(bool value) => OnPropertyChanged(nameof(VolumeLabel));

    /// <summary>Push the effective volume to the live session, if any.</summary>
    private void ApplyVolume()
    {
        if (_session is not null && IsConnected)
            _session.SetVolumeAsync(EffectiveVolumeDb)
                .SafeFireAndForget(ex => OnLog($"Volume update failed: {ex.Message}"));
    }

    // ---- Live updates ------------------------------------------------------

    private void OnUiTick(object? sender, EventArgs e)
    {
        // Runs on the UI thread (DispatcherTimer). Reads the session's lock-free
        // cross-thread surface only — PeakLevels (volatile floats) and PacketsSent
        // (interlocked) — which the audio thread writes, so no marshalling is needed.
        if (_session is null) return;
        var (l, r) = _session.PeakLevels;
        PeakLeft = l;
        PeakRight = r;
        // Peak-hold falls ~3% of the bar per 50 ms tick (~1.6 s top-to-bottom).
        PeakHoldLeft = VuMeter.Hold((float)PeakHoldLeft, l, 0.03f);
        PeakHoldRight = VuMeter.Hold((float)PeakHoldRight, r, 0.03f);

        long packets = _session.PacketsSent;
        StatsText = IsConnected ? $"{packets:N0} paquets · {_settings.SampleRate / 1000.0:0.#} kHz · {_settings.Channels}ch" : "";
    }

    private void OnMetadataChanged(TrackMetadata m) => _dispatcher.Invoke(() =>
    {
        TrackTitle = m.Title;
        TrackArtist = m.Artist;
        TrackAlbum = m.Album;
        TrackSource = FriendlySource(m.SourceApp);
        HasTrack = m.HasText;
        Artwork = ToImage(m.Artwork);
        HasArtwork = Artwork is not null;
        ApplyArtworkAccent();
    });

    /// <summary>
    /// §7.2 — re-tint the app accent from the current cover art so accented controls
    /// echo the album, falling back to the Windows system accent when there's no art.
    /// </summary>
    private void ApplyArtworkAccent()
    {
        if (HasArtwork && AccentColorExtractor.FromImage(Artwork) is { } accent)
            AccentService.Apply(accent);
        else
            AccentService.Reset();
    }

    private void OnStateChanged(object? sender, AirPlayStateEventArgs e) => _dispatcher.Invoke(() =>
    {
        // While retrying, keep the "Reconnexion… tentative N" line; only a real
        // connection (Streaming) is allowed to overwrite it.
        if (!IsReconnecting || e.State is AirPlayState.Streaming)
            StatusText = e.Message ?? e.State.ToString();
        IsConnected = e.State is AirPlayState.Streaming;

        if (IsConnected)
        {
            ReconnectAttempt = 0;       // a good connection resets the backoff
            IsReconnecting = false;
        }

        if (e.State is AirPlayState.Disconnected or AirPlayState.Error)
        {
            _uiTimer.Stop();
            PeakLeft = PeakRight = 0;
            PeakHoldLeft = PeakHoldRight = 0;
            if (_session is not null)
            {
                _session.StateChanged -= OnStateChanged;
                _session.Log -= OnLog;
                _session.MetadataChanged -= OnMetadataChanged;
                _session = null;
            }
            ClearTrack();

            // Auto-reconnect if the user still wants the connection.
            if (_userWantsConnection && AutoReconnect)
                StartReconnectLoop();
        }
    });

    private void StartReconnectLoop()
    {
        if (IsReconnecting) return;     // a loop is already running
        IsReconnecting = true;
        _reconnectCts = new CancellationTokenSource();
        ReconnectLoopAsync(_reconnectCts.Token)
            .SafeFireAndForget(ex => OnLog($"Reconnect loop error: {ex.Message}"));
    }

    /// <summary>
    /// Retry the connection with exponential backoff (3 → 6 → 12 → 24 → 30 s, capped),
    /// surfacing the attempt count in the status line, until we reconnect or the user
    /// cancels. Started from <see cref="OnStateChanged"/>, so it runs on the UI thread.
    /// </summary>
    private async Task ReconnectLoopAsync(CancellationToken ct)
    {
        try
        {
            while (_userWantsConnection && !IsConnected && !ct.IsCancellationRequested)
            {
                ReconnectAttempt++;
                int delaySec = Math.Min(3 * (1 << Math.Min(ReconnectAttempt - 1, 4)), 30);
                StatusText = $"Reconnexion… tentative {ReconnectAttempt} (dans {delaySec} s)";
                OnLog($"Auto-reconnect attempt {ReconnectAttempt} in {delaySec} s…");

                try { await Task.Delay(TimeSpan.FromSeconds(delaySec), ct); }
                catch (OperationCanceledException) { break; }

                if (!_userWantsConnection || IsConnected || ct.IsCancellationRequested) break;
                if (_session is null)
                    await ConnectInternalAsync();
                // On success OnStateChanged flips IsConnected (loop exits); on failure it
                // nulls the session and the loop retries with a longer backoff.
            }
        }
        finally
        {
            IsReconnecting = false;
        }
    }

    private void ClearTrack()
    {
        TrackTitle = TrackArtist = TrackAlbum = TrackSource = "";
        Artwork = null;
        HasArtwork = HasTrack = false;
        AccentService.Reset();   // drop the album-derived accent (§7.2)
    }

    private void PersistSettings()
    {
        _settings.ReceiverHost = ReceiverHost.Trim();
        _settings.RtspPort = RtspPort;
        _settings.SenderName = SenderName.Trim();
        _settings.LatencySamples = (int)Math.Round(LatencyMs / 1000.0 * _settings.SampleRate);
        _settings.UseTestTone = UseTestTone;
        _settings.AutoReconnect = AutoReconnect;
        _settings.SendMetadata = SendMetadata;
        _settings.MuteLocalDuringStream = MuteLocalDuringStream;
        _settings.SilenceTimeoutSeconds = Math.Max(0, SilenceTimeoutSeconds);
        _settings.AutoConnectOnStartup = AutoConnectOnStartup;
        _settings.StartMinimized = StartMinimized;
        _settings.MinimizeToTray = MinimizeToTray;
        _settings.StartWithWindows = StartWithWindows;
        _settings.VolumeDb = VolumeDb;
        try { SettingsStore.Save(_settings); } catch { /* non-fatal */ }
    }

    private void OnLog(string line) => _dispatcher.Invoke(() =>
    {
        LogLines.Add(new LogEntry(DateTime.Now, LogClassifier.Classify(line), line));
        while (LogLines.Count > 200) LogLines.RemoveAt(0);
    });

    /// <summary>Re-apply the severity filter when the threshold changes.</summary>
    partial void OnMinLogLevelChanged(LogLevel value) => LogView.Refresh();

    /// <summary>Copy the currently-visible (filtered) log lines to the clipboard.</summary>
    [RelayCommand]
    private void CopyLog()
    {
        var text = string.Join(Environment.NewLine, LogView.Cast<LogEntry>().Select(e => e.Display));
        if (text.Length == 0) return;
        try { Clipboard.SetText(text); } catch { /* clipboard busy/locked */ }
    }

    /// <summary>Empty the activity log.</summary>
    [RelayCommand]
    private void ClearLog() => LogLines.Clear();

    /// <summary>Save the complete log (all levels, with severity tags) to a text file.</summary>
    [RelayCommand]
    private async Task SaveLogAsync()
    {
        var dlg = new Microsoft.Win32.SaveFileDialog
        {
            Title = "Enregistrer le journal",
            Filter = "Fichier texte (*.txt)|*.txt|Tous les fichiers (*.*)|*.*",
            FileName = $"TuneBladePi-log-{DateTime.Now:yyyyMMdd-HHmmss}.txt",
            DefaultExt = ".txt",
        };
        if (dlg.ShowDialog() != true) return;
        try
        {
            var lines = LogLines.Select(e => $"{e.Time:yyyy-MM-dd HH:mm:ss} [{e.Level,-7}] {e.Text}");
            await File.WriteAllLinesAsync(dlg.FileName, lines);
            OnLog($"Log saved to {dlg.FileName}");
        }
        catch (Exception ex) { OnLog($"Could not save log: {ex.Message}"); }
    }

    private static ImageSource? ToImage(byte[]? bytes)
    {
        if (bytes is not { Length: > 0 }) return null;
        try
        {
            var bmp = new BitmapImage();
            using var ms = new MemoryStream(bytes);
            bmp.BeginInit();
            bmp.CacheOption = BitmapCacheOption.OnLoad;
            bmp.StreamSource = ms;
            bmp.EndInit();
            bmp.Freeze();
            return bmp;
        }
        catch { return null; }
    }

    private static string FriendlySource(string appId) => SourceAppNames.Friendly(appId);
}
