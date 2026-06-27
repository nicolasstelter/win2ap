using System.Net;

namespace TuneBladePi.Core.Common;

/// <summary>
/// Validates a receiver address the same way the connect path will resolve it:
/// any literal IPv4/IPv6 address, or a syntactically valid DNS/host name, is
/// acceptable. Pure (no DNS lookup), so the UI can gate Connect instantly and the
/// rule can be unit-tested without a network.
/// </summary>
public static class HostValidation
{
    /// <summary>True when <paramref name="host"/> is a usable IP literal or host name.</summary>
    public static bool IsValidHostOrIp(string? host)
    {
        if (string.IsNullOrWhiteSpace(host)) return false;
        string h = host.Trim();
        if (IPAddress.TryParse(h, out _)) return true;
        return Uri.CheckHostName(h) != UriHostNameType.Unknown;
    }
}
