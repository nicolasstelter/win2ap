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
    public const int DefaultDelayMs = 80;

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

        if (TryEnvInt("WIN2AP_PREBUFFER_FRAMES", out var envPrebuffer) && envPrebuffer >= 1)
            prebuffer = envPrebuffer;

        if (TryEnvInt("WIN2AP_RTP_BUFFER_PACKETS", out var envRtp) && envRtp >= 4)
            rtpPackets = envRtp;

        var latencyFrames = DelayMsToFrames(delayMs);
        if (delaySource != OverrideSource.Cli &&
            TryEnvInt("WIN2AP_LATENCY_FRAMES", out var envFrames) && envFrames > 0)
        {
            latencyFrames = envFrames;
            if (!TryEnvInt("WIN2AP_LATENCY_MS", out _))
                delayMs = FramesToDelayMs(envFrames);
        }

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

        if (TryEnvInt("WIN2AP_LATENCY_MS", out var envMs) && IsValidDelay(envMs))
            return (envMs, OverrideSource.Environment);

        if (IsValidDelay(settings.PlaybackDelayMs))
            return (settings.PlaybackDelayMs, OverrideSource.Settings);

        return (DefaultDelayMs, OverrideSource.Default);
    }

    private static (string preset, OverrideSource source) ResolveQuality(AppSettings settings, StreamProfileOverrides? cli)
    {
        if (!string.IsNullOrWhiteSpace(cli?.QualityPreset) && IsValidPreset(cli.QualityPreset))
            return (cli.QualityPreset.ToLowerInvariant(), OverrideSource.Cli);

        var envPreset = Environment.GetEnvironmentVariable("WIN2AP_QUALITY_PRESET");
        if (!string.IsNullOrWhiteSpace(envPreset) && IsValidPreset(envPreset))
            return (envPreset.ToLowerInvariant(), OverrideSource.Environment);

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

    private static (int prebuffer, int rtpPackets) PresetBuffers(string preset, int msPackets) =>
        preset switch
        {
            "stable" => (4, Math.Max(12, msPackets * 2)),
            "fidelity" => (1, msPackets),
            _ => (1, msPackets),
        };

    private static int MsToPackets(int delayMs) =>
        Math.Max(4, (int)Math.Ceiling(delayMs / 1000.0 * SampleRate / FrameSamples));

    public static int DelayMsToFrames(int delayMs) =>
        (int)Math.Round(delayMs / 1000.0 * SampleRate);

    private static int FramesToDelayMs(int frames) =>
        (int)Math.Round(frames / (double)SampleRate * 1000.0);

    private static bool TryEnvInt(string name, out int value)
    {
        value = 0;
        var raw = Environment.GetEnvironmentVariable(name);
        return !string.IsNullOrWhiteSpace(raw) && int.TryParse(raw, out value);
    }
}