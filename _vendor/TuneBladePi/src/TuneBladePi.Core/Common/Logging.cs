namespace TuneBladePi.Core.Common;

/// <summary>Severity of an activity-log line, used to colour and filter the log.</summary>
public enum LogLevel
{
    Info,
    Warning,
    Error,
}

/// <summary>
/// Classifies a free-text log line into a <see cref="LogLevel"/>. The Core's log
/// channel is a plain <c>Action&lt;string&gt;</c> shared by many components, so
/// rather than thread a level through every call site we infer it from well-known
/// keywords (both English code messages and the French user-facing ones). Centralised
/// here so the rule is testable and consistent.
/// </summary>
public static class LogClassifier
{
    private static readonly string[] ErrorMarkers =
    [
        "fail", "error", "exception", "could not", "unable",
        "refus", "introuvable", "injoignable", "dépassé", "invalide",
    ];

    private static readonly string[] WarningMarkers =
    [
        "warn", "firewall", "pare-feu", "reconnect", "retry", "tentative",
        "drop", "perdu", "occupé", "stall", "starve",
    ];

    public static LogLevel Classify(string message)
    {
        if (string.IsNullOrEmpty(message)) return LogLevel.Info;
        string m = message.ToLowerInvariant();

        foreach (var marker in ErrorMarkers)
            if (m.Contains(marker)) return LogLevel.Error;
        foreach (var marker in WarningMarkers)
            if (m.Contains(marker)) return LogLevel.Warning;

        return LogLevel.Info;
    }
}
