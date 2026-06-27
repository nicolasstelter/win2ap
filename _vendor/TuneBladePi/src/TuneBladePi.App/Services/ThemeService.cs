using System.Windows;
using Wpf.Ui.Appearance;
using Wpf.Ui.Controls;

namespace TuneBladePi.App.Services;

/// <summary>
/// Applies the user's chosen UI theme (Dark / Light / System) through WPF-UI's
/// <see cref="ApplicationThemeManager"/> (§7.5). "System" mirrors the current OS
/// light/dark setting and keeps following it live via a <see cref="SystemThemeWatcher"/>
/// pinned to the main window; "Dark" / "Light" force a fixed appearance. The chosen
/// key is persisted in <c>StreamSettings.Theme</c>; the default stays Dark.
/// </summary>
public static class ThemeService
{
    /// <summary>Canonical theme keys persisted in settings (must match StreamSettings.Theme).</summary>
    public const string Dark = "Dark";
    public const string Light = "Light";
    public const string System = "System";

    /// <summary>
    /// Apply <paramref name="theme"/> to the whole application. <paramref name="window"/>
    /// is required so the "System" mode can watch the OS for live light/dark switches —
    /// pass the main window. Unknown / null values fall back to Dark (the app default).
    /// </summary>
    public static void Apply(string? theme, Window window)
    {
        ArgumentNullException.ThrowIfNull(window);

        // Detach any previous system watcher first; only "System" re-attaches it, so
        // switching Dark/Light from System cleanly stops following the OS.
        try { SystemThemeWatcher.UnWatch(window); } catch { /* was not watching */ }

        switch (theme)
        {
            case Light:
                ApplicationThemeManager.Apply(ApplicationTheme.Light, WindowBackdropType.Mica, true);
                break;
            case System:
                ApplicationThemeManager.Apply(ResolveSystemTheme(), WindowBackdropType.Mica, true);
                SystemThemeWatcher.Watch(window, WindowBackdropType.Mica, true);
                break;
            default:
                ApplicationThemeManager.Apply(ApplicationTheme.Dark, WindowBackdropType.Mica, true);
                break;
        }
    }

    /// <summary>Collapse the rich OS theme set onto our two-way Light/Dark choice.</summary>
    private static ApplicationTheme ResolveSystemTheme() =>
        ApplicationThemeManager.GetSystemTheme() switch
        {
            SystemTheme.Dark or SystemTheme.HCBlack or SystemTheme.Glow
                or SystemTheme.CapturedMotion or SystemTheme.Sunrise or SystemTheme.Flow
                => ApplicationTheme.Dark,
            _ => ApplicationTheme.Light,
        };
}
