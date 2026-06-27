using Zeroconf;

const string type = "_raop._tcp.local.";
var hosts = await ZeroconfResolver.ResolveAsync(type, scanTime: TimeSpan.FromSeconds(4));
foreach (var host in hosts)
{
    var svc = host.Services.Values.FirstOrDefault(s => (s.Name ?? "").Contains("_raop._tcp"));
    if (svc is null) continue;
    var ip = host.IPAddresses?.FirstOrDefault(a => !a.Contains(':')) ?? host.IPAddress;
    Console.WriteLine($"=== {host.DisplayName} {ip}:{svc.Port} ===");
    foreach (var (k, v) in svc.Properties.SelectMany(p => p))
        Console.WriteLine($"  {k}={v}");
}
