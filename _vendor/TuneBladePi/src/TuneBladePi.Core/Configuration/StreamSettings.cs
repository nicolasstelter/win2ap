namespace TuneBladePi.Core.Configuration;

/// <summary>
/// Every user-tunable parameter for an AirPlay (RAOP) streaming session.
/// Bound directly to the settings panel in the UI and persisted to JSON via
/// <see cref="SettingsStore"/>. Defaults target the fixed-IP Raspberry Pi
/// running shairport-sync described in the project.
/// </summary>
public sealed class StreamSettings
{
    /// <summary>Fixed IPv4 of the Raspberry Pi running shairport-sync.</summary>
    public string ReceiverHost { get; set; } = "192.168.129.12";

    /// <summary>RTSP control port shairport-sync listens on (its default is 5000).</summary>
    public int RtspPort { get; set; } = 5000;

    /// <summary>Friendly name announced to the receiver / shown in logs.</summary>
    public string SenderName { get; set; } = "TuneBladePi";

    /// <summary>
    /// Output volume on the AirPlay dB scale: 0 = loudest, -30 ≈ quiet,
    /// -144 = mute. shairport-sync maps this onto its own mixer.
    /// </summary>
    public double VolumeDb { get; set; } = -20.0;

    /// <summary>PCM sample rate. The RAOP standard (and shairport-sync) is 44100.</summary>
    public int SampleRate { get; set; } = 44100;

    /// <summary>Channel count. Stereo = 2 (the only RAOP-supported value here).</summary>
    public int Channels { get; set; } = 2;

    /// <summary>Bits per sample. RAOP carries 16-bit audio.</summary>
    public int BitsPerSample { get; set; } = 16;

    /// <summary>
    /// Samples per ALAC frame / RTP audio packet. The RAOP standard is 352;
    /// the SDP fmtp line and the receiver's de-jitter buffer assume it.
    /// </summary>
    public int FramesPerPacket { get; set; } = 352;

    /// <summary>
    /// Playback latency requested from the receiver, in audio samples. iTunes
    /// uses 88200 (2 s @ 44.1 kHz); shairport-sync honours the announced value.
    /// Exposed in ms in the UI and converted on the fly.
    /// </summary>
    public int LatencySamples { get; set; } = 88200;

    /// <summary>Reconnect automatically if the RTSP/RTP session drops.</summary>
    public bool AutoReconnect { get; set; } = true;

    /// <summary>
    /// Forward the Windows "now playing" track info (title/artist/album, cover
    /// art and progress) to the receiver so it can display it. No receiver-side
    /// changes required — uses shairport-sync's standard metadata channel.
    /// </summary>
    public bool SendMetadata { get; set; } = true;

    /// <summary>
    /// Use a built-in sine test tone instead of the WASAPI loopback capture.
    /// Lets the network path (RTSP + RTP) be validated without playing audio.
    /// </summary>
    public bool UseTestTone { get; set; } = false;

    /// <summary>
    /// Mute the local Windows speakers while streaming so the program isn't heard
    /// twice (once locally, once on the Pi). WASAPI loopback keeps capturing while
    /// the endpoint is muted, so the Pi still receives audio. Restored on disconnect.
    /// </summary>
    public bool MuteLocalDuringStream { get; set; } = true;

    /// <summary>Seconds to wait for the TCP/RTSP handshake before giving up.</summary>
    public int ConnectTimeoutSeconds { get; set; } = 5;

    /// <summary>
    /// Pause the stream (and tell the Pi) after this many seconds of near-silence,
    /// resuming instantly when audio returns. 0 disables silence auto-pause.
    /// </summary>
    public int SilenceTimeoutSeconds { get; set; } = 0;

    /// <summary>Connect to the saved receiver automatically when the app launches.</summary>
    public bool AutoConnectOnStartup { get; set; } = false;

    /// <summary>Start the app minimised to the notification area.</summary>
    public bool StartMinimized { get; set; } = false;

    /// <summary>Minimise to the notification-area tray instead of the taskbar.</summary>
    public bool MinimizeToTray { get; set; } = true;

    /// <summary>
    /// Launch TuneBladePi automatically when the user signs in to Windows
    /// (implemented with an HKCU\...\Run registry value, no admin rights needed).
    /// </summary>
    public bool StartWithWindows { get; set; } = false;

    /// <summary>
    /// WASAPI render endpoint device id to capture, or null/empty for the system
    /// default. Lets the user pick which output is streamed.
    /// </summary>
    public string? RenderDeviceId { get; set; }

    /// <summary>
    /// PID of the single application whose audio to capture (Windows process-loopback
    /// API), or null to capture the whole Windows mix. Per-application capture needs
    /// Windows 10 build 20348 / Windows 11; on older systems this is ignored.
    /// </summary>
    public uint? CaptureProcessId { get; set; }

    /// <summary>Maximum cover-art edge in pixels sent to the Pi (downscaled if larger).</summary>
    public int MaxArtworkEdge { get; set; } = 600;

    /// <summary>UI theme: "Dark", "Light" or "System".</summary>
    public string Theme { get; set; } = "Dark";

    /// <summary>
    /// Send POST /auth-setup before the RTSP handshake. Required for Apple TV
    /// and many AirPlay 2 speakers; safe to skip for plain shairport-sync.
    /// </summary>
    public bool UseAuthSetup { get; set; } = true;

    /// <summary>Skip OPTIONS if the receiver rejects it (some Apple TVs).</summary>
    public bool SkipOptions { get; set; } = false;

    /// <summary>Convenience: target time covered by one packet, in milliseconds.</summary>
    public double PacketDurationMs => 1000.0 * FramesPerPacket / SampleRate;

    public StreamSettings Clone() => (StreamSettings)MemberwiseClone();
}
