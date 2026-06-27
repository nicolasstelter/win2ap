namespace TuneBladePi.Core.Metadata;

/// <summary>
/// Maps the raw "source application" id that Windows reports for the current
/// media session (e.g. an AUMID like <c>Spotify.exe</c> or
/// <c>Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic</c>) onto a short,
/// human-friendly label for the "now playing from" line. Pure string logic, kept
/// in Core so it is testable and reusable by any front-end.
/// </summary>
public static class SourceAppNames
{
    public static string Friendly(string? appId)
    {
        if (string.IsNullOrWhiteSpace(appId)) return "";

        string s = appId.ToLowerInvariant();
        if (s.Contains("spotify")) return "Spotify";
        if (s.Contains("chrome")) return "Chrome";
        if (s.Contains("msedge") || s.Contains("edge")) return "Edge";
        if (s.Contains("firefox")) return "Firefox";
        if (s.Contains("vlc")) return "VLC";
        if (s.Contains("zune") || s.Contains("media")) return "Media Player";

        // Unknown AUMID — strip the "!entry-point" suffix so we show just the package.
        int bang = appId.IndexOf('!');
        return bang > 0 ? appId[..bang] : appId;
    }
}
