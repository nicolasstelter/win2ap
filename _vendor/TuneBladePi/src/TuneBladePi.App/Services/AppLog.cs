using System.IO;

namespace TuneBladePi.App.Services;

/// <summary>
/// Minimal crash logger. Appends unhandled-exception details to a rolling file
/// under <c>%LOCALAPPDATA%\TuneBladePi\logs</c> so a crash always leaves a trace
/// the user (or we) can inspect, instead of the app vanishing silently.
/// </summary>
internal static class AppLog
{
    /// <summary>Directory that holds the crash log (created on first write).</summary>
    public static string LogDirectory { get; } = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
        "TuneBladePi", "logs");

    /// <summary>Full path of the rolling crash log file.</summary>
    public static string CrashLogPath => Path.Combine(LogDirectory, "crash.log");

    /// <summary>Append a timestamped exception entry. Never throws.</summary>
    public static void WriteCrash(string source, Exception ex)
    {
        try
        {
            Directory.CreateDirectory(LogDirectory);
            string entry =
                $"==== {DateTime.Now:yyyy-MM-dd HH:mm:ss} [{source}] ===={Environment.NewLine}" +
                ex + Environment.NewLine + Environment.NewLine;
            File.AppendAllText(CrashLogPath, entry);
        }
        catch
        {
            // A logger that throws would defeat its own purpose — swallow everything.
        }
    }
}
