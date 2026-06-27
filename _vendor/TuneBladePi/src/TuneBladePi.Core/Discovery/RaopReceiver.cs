namespace TuneBladePi.Core.Discovery;

/// <summary>
/// A RAOP (AirPlay 1) receiver discovered on the LAN via mDNS / DNS-SD.
/// </summary>
public sealed record RaopReceiver(string Name, string Host, int Port, IReadOnlyList<string> Txt = null!)
{
    public IReadOnlyList<string> Txt { get; init; } = Txt ?? Array.Empty<string>();

    /// <summary>Label for the device picker, e.g. "moOde  ·  192.168.129.12:5000".</summary>
    public string Display => $"{Name}  ·  {Host}:{Port}";
}
