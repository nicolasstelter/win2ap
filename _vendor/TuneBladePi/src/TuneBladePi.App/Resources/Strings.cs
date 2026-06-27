using System.Globalization;
using System.Resources;
using System.Runtime.CompilerServices;

namespace TuneBladePi.App.Resources;

/// <summary>
/// Compile-checked accessor for the localized UI strings held in
/// <c>Strings.resx</c> (neutral / English fallback) and its culture satellites
/// such as <c>Strings.fr.resx</c> (French). Each property name matches a key in
/// the .resx, and lookups honour <see cref="CultureInfo.CurrentUICulture"/>, so a
/// French Windows shows the French text automatically with English as the fallback.
/// </summary>
/// <remarks>
/// This is hand-written and <c>public</c> on purpose: WPF XAML reaches these
/// members through <c>{x:Static res:Strings.Key}</c>, which cannot see the
/// <c>internal</c> class the MSBuild strongly-typed generator would emit. Each
/// getter passes no key and relies on <see cref="CallerMemberNameAttribute"/>, so
/// the property name <em>is</em> the resource key — a mismatch never compiles wrong,
/// it simply falls back to the key text at runtime, and a missing key is obvious.
/// </remarks>
public static class Strings
{
    private static readonly ResourceManager Manager =
        new("TuneBladePi.App.Resources.Strings", typeof(Strings).Assembly);

    /// <summary>Looks up the resource whose key is the calling property's name.</summary>
    private static string Get([CallerMemberName] string key = "") =>
        Manager.GetString(key, CultureInfo.CurrentUICulture) ?? key;

    // Common (reused across pages)
    public static string Common_Connect => Get();
    public static string Common_Disconnect => Get();
    public static string Common_Connecting => Get();
    public static string Common_Cancel => Get();
    public static string Common_Scan => Get();
    public static string Common_Refresh => Get();
    public static string Common_Copy => Get();
    public static string Common_Clear => Get();
    public static string Common_Save => Get();

    // System tray menu
    public static string Tray_Open => Get();
    public static string Tray_Mute => Get();
    public static string Tray_Quit => Get();

    // Window / title bar
    public static string Window_TitleBar => Get();

    // Firewall banner
    public static string Firewall_Heading => Get();
    public static string Firewall_Body => Get();
    public static string Firewall_Action => Get();

    // Reconnect banner
    public static string Reconnect_Heading => Get();

    // Navigation
    public static string Nav_NowPlaying => Get();
    public static string Nav_Devices => Get();
    public static string Nav_Settings => Get();
    public static string Nav_Log => Get();
    public static string Nav_AutomationName => Get();

    // Now playing page
    public static string NowPlaying_NoMedia => Get();
    public static string NowPlaying_NoMediaHint => Get();
    public static string NowPlaying_TestConnection => Get();
    public static string NowPlaying_Volume => Get();
    public static string NowPlaying_MuteTooltip => Get();

    // Accessibility names
    public static string A11y_AlbumArt => Get();
    public static string A11y_VuMeter => Get();
    public static string A11y_Mute => Get();

    // Devices page
    public static string Devices_Discovered => Get();
    public static string Devices_DiscoveredTooltip => Get();
    public static string Devices_PiIp => Get();
    public static string Devices_PiIpTooltip => Get();
    public static string Devices_RtspPort => Get();
    public static string Devices_RtspPortTooltip => Get();
    public static string Devices_SenderName => Get();
    public static string Devices_SenderNameTooltip => Get();
    public static string Devices_Output => Get();
    public static string Devices_OutputTooltip => Get();
    public static string Devices_Source => Get();
    public static string Devices_SourceTooltip => Get();
    public static string Devices_SourceUnsupported => Get();

    // Settings page
    public static string Settings_Latency => Get();
    public static string Settings_LatencyTooltip => Get();
    public static string Settings_Silence => Get();
    public static string Settings_SilenceTooltip => Get();
    public static string Settings_SendMetadata => Get();
    public static string Settings_MuteLocal => Get();
    public static string Settings_TestTone => Get();
    public static string Settings_AutoReconnect => Get();
    public static string Settings_Appearance => Get();
    public static string Settings_Theme => Get();
    public static string Settings_ThemeTooltip => Get();
    public static string Settings_StartupSection => Get();
    public static string Settings_AutoConnect => Get();
    public static string Settings_MinimizeToTray => Get();
    public static string Settings_StartMinimized => Get();
    public static string Settings_StartWithWindows => Get();

    // Log page
    public static string Log_LevelLabel => Get();
    public static string Log_FilterTooltip => Get();
    public static string Log_FilterName => Get();
    public static string Log_CopyTooltip => Get();
    public static string Log_ClearTooltip => Get();
    public static string Log_SaveTooltip => Get();
    public static string Log_ListName => Get();

    // About card
    public static string About_Heading => Get();
    public static string About_Tagline => Get();
}
