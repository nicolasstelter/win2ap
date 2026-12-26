namespace WinAirPlay;

internal enum OverrideSource
{
    Cli,
    Environment,
    Settings,
    Default,
}

internal sealed class StreamProfileOverrides
{
    public int? DelayMs { get; init; }
    public string? QualityPreset { get; init; }
}

internal sealed class EffectiveStreamProfile
{
    public string QualityPreset { get; init; } = "balanced";
    public int PlaybackDelayMs { get; init; } = 80;
    public int LatencyFrames { get; init; }
    public int PrebufferFrames { get; init; } = 1;
    public int RtpBufferPackets { get; init; }
    public OverrideSource DelaySource { get; init; }
    public OverrideSource QualitySource { get; init; }

    public string SummaryLine =>
        $"stream profile: quality={QualityPreset} delay={PlaybackDelayMs}ms (delay={DelaySource.ToString().ToLowerInvariant()}, quality={QualitySource.ToString().ToLowerInvariant()})";
}

internal static class StreamingProfileResolver
{
    private const int SampleRate = 44100;
    private const int FrameSamples = 352;
    public const int MinDelayMs = 30;
    public const int MaxDelayMs = 500;
    /// <summary>UI / buffer sizing anchor (ms).</summary>
    public const int DefaultDelayMs = 80;

    /// <summary>Legacy tuned RTP scheduling lead paired with <see cref="DefaultDelayMs"/> (~100ms on-wire).</summary>
    public const int DefaultLatencyFrames = 4410;

    private static readonly HashSet<string> ValidPresets = new(StringComparer.OrdinalIgnoreCase)
    {
        "balanced", "fidelity", "stable",
    };

    public static bool IsValidPreset(string? preset) =>
        !string.IsNullOrWhiteSpace(preset) && ValidPresets.Contains(preset);

    public static bool IsValidDelay(int delayMs) =>
        delayMs is >= MinDelayMs and <= MaxDelayMs;

    public static EffectiveStreamProfile Resolve(AppSettings settings, StreamProfileOverrides? cli = null)
    {
        var (delayMs, delaySource) = ResolveDelay(settings, cli);
        var (preset, qualitySource) = ResolveQuality(settings, cli);
        preset = NormalizePreset(preset);

        var msPackets = MsToPackets(delayMs);
        var (prebuffer, rtpPackets) = PresetBuffers(preset, msPackets);
        var latencyFrames = DelayMsToLatencyFrames(delayMs);

        return new EffectiveStreamProfile
        {
            QualityPreset = preset,
            PlaybackDelayMs = delayMs,
            LatencyFrames = latencyFrames,
            PrebufferFrames = prebuffer,
            RtpBufferPackets = rtpPackets,
            DelaySource = delaySource,
            QualitySource = qualitySource,
        };
    }

    private static (int delayMs, OverrideSource source) ResolveDelay(AppSettings settings, StreamProfileOverrides? cli)
    {
        if (cli?.DelayMs is { } cliDelay && IsValidDelay(cliDelay))
            return (cliDelay, OverrideSource.Cli);

        if (IsValidDelay(settings.PlaybackDelayMs))
            return (settings.PlaybackDelayMs, OverrideSource.Settings);

        return (DefaultDelayMs, OverrideSource.Default);
    }

    private static (string preset, OverrideSource source) ResolveQuality(AppSettings settings, StreamProfileOverrides? cli)
    {
        if (!string.IsNullOrWhiteSpace(cli?.QualityPreset) && IsValidPreset(cli.QualityPreset))
            return (cli.QualityPreset.ToLowerInvariant(), OverrideSource.Cli);

        if (IsValidPreset(settings.StreamingQualityPreset))
            return (settings.StreamingQualityPreset.ToLowerInvariant(), OverrideSource.Settings);

        return ("balanced", OverrideSource.Default);
    }

    private static string NormalizePreset(string preset) =>
        preset.ToLowerInvariant() switch
        {
            "fidelity" => "fidelity",
            "stable" => "stable",
            _ => "balanced",
        };

    private const int MaxRtpBufferPackets = 260;

    private static (int prebuffer, int rtpPackets) PresetBuffers(string preset, int msPackets) =>
        preset switch
        {
            // Responsive — minimal buffering; best on a strong LAN.
            "fidelity" => (1, msPackets),
            // Smooth — extra headroom for weak Wi‑Fi (up to upstream ~2.1s ring).
            "stable" => (6, Math.Clamp(Math.Max(64, msPackets * 4), msPackets, MaxRtpBufferPackets)),
            // Balanced — deeper RTP ring for link survival (~120–180+ packets typical).
            _ => (6, Math.Clamp(Math.Max(120, msPackets + 80), msPackets, MaxRtpBufferPackets)),
        };

    private static int MsToPackets(int delayMs) =>
        Math.Max(4, (int)Math.Ceiling(delayMs / 1000.0 * SampleRate / FrameSamples));

    /// <summary>Maps UI delay ms to RTP frame lead using the historical 80ms ↔ 4410 frames tuning.</summary>
    public static int DelayMsToLatencyFrames(int delayMs) =>
        (int)Math.Round(delayMs * (DefaultLatencyFrames / (double)DefaultDelayMs));
}