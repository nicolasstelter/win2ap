using TuneBladePi.Core.Common;

namespace TuneBladePi.App.ViewModels;

/// <summary>
/// One line in the activity log: a timestamp, an inferred <see cref="LogLevel"/>
/// (used to colour and filter the line) and the raw message text. The level is
/// computed once via <see cref="LogClassifier"/> when the line is added.
/// </summary>
public sealed record LogEntry(DateTime Time, LogLevel Level, string Text)
{
    /// <summary>Timestamped one-line form shown in the log list and copied to the clipboard.</summary>
    public string Display => $"{Time:HH:mm:ss}  {Text}";
}

/// <summary>
/// A selectable severity threshold for the log filter combo: only lines whose level
/// is at or above <see cref="Level"/> are shown. <see cref="LogLevel.Info"/> means
/// "show everything".
/// </summary>
public sealed record LogLevelOption(LogLevel Level, string Label);
