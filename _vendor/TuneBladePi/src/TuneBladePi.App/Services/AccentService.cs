using System.Windows.Media;
using Wpf.Ui.Appearance;

namespace TuneBladePi.App.Services;

/// <summary>
/// Applies (or resets) the application accent colour (§7.2). Setting a custom accent
/// re-tints every accented control — Primary buttons, toggles, the volume slider — so
/// the UI visually echoes the current album art. Resetting restores the Windows
/// system accent. All calls touch WPF-UI's accent resources, so use them on the UI thread.
/// </summary>
public static class AccentService
{
    /// <summary>Tint the app's accent to <paramref name="accent"/> for the current theme.</summary>
    public static void Apply(Color accent) =>
        ApplicationAccentColorManager.Apply(accent, ApplicationThemeManager.GetAppTheme());

    /// <summary>Restore the Windows system accent (used when there's no artwork).</summary>
    public static void Reset() => ApplicationAccentColorManager.ApplySystemAccent();
}
