using Zeroconf;

namespace TuneBladePi.Core.Discovery;

/// <summary>
/// Browses the LAN for shairport-sync / AirPlay 1 receivers advertised as
/// "_raop._tcp.local." over mDNS, so the user can pick a device from a list
/// instead of typing its IP. Manual entry stays available alongside this.
/// </summary>
public static class RaopDiscovery
{
    private const string RaopServiceType = "_raop._tcp.local.";

    /// <summary>
    /// Run one mDNS scan and return the receivers found, de-duplicated by host:port
    /// and sorted by name. Never throws for an empty network — it just returns [].
    /// </summary>
    public static async Task<IReadOnlyList<RaopReceiver>> DiscoverAsync(
        TimeSpan timeout, CancellationToken ct = default)
    {
        var hosts = await ZeroconfResolver
            .ResolveAsync(RaopServiceType, scanTime: timeout, cancellationToken: ct)
            .ConfigureAwait(false);

        var found = new List<RaopReceiver>();
        foreach (var host in hosts)
        {
            // The Services dictionary is keyed by the full instance name
            // (e.g. "9933CEFD2800@Hifi._raop._tcp.local."), not the bare service
            // type, so match on the service whose name is the RAOP type instead.
            var svc = host.Services.Values.FirstOrDefault(
                s => (s.Name ?? "").Contains("_raop._tcp", StringComparison.OrdinalIgnoreCase));
            if (svc is null) continue;

            // Prefer an IPv4 address; RAOP/shairport listens on v4.
            string? ip = host.IPAddresses?.FirstOrDefault(a => !a.Contains(':'))
                         ?? (string.IsNullOrWhiteSpace(host.IPAddress) ? null : host.IPAddress);
            if (ip is null) continue;

            var txt = svc.Properties
                .SelectMany(p => p)
                .Select(kv => $"{kv.Key}={kv.Value}")
                .ToList();

            found.Add(new RaopReceiver(FriendlyName(host), ip, svc.Port, txt));
        }

        return found
            .GroupBy(r => $"{r.Host}:{r.Port}")
            .Select(g => g.First())
            .OrderBy(r => r.Name, StringComparer.OrdinalIgnoreCase)
            .ToList();
    }

    // RAOP instance names look like "B827EB0A1B2C@moOde"; strip the MAC prefix so
    // the picker shows the human name. Fall back to the IP if there's nothing left.
    private static string FriendlyName(IZeroconfHost host)
    {
        string raw = host.DisplayName ?? "";
        int at = raw.IndexOf('@');
        if (at >= 0 && at + 1 < raw.Length) raw = raw[(at + 1)..];
        return string.IsNullOrWhiteSpace(raw) ? host.IPAddress : raw;
    }
}
