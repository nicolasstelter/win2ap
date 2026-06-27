using System.Diagnostics;
using System.Net;

namespace TuneBladePi.App.Services;

/// <summary>
/// Adds the one inbound-UDP Windows Firewall rule TuneBladePi needs so the Pi's
/// RAOP timing requests reach us (without it, audio buffers but never plays). The
/// rule is scoped to <em>this executable</em> (and, when known, to the receiver IP)
/// so it opens nothing else. Adding a firewall rule requires admin, so we relaunch
/// <c>netsh</c> elevated via the UAC "runas" verb.
/// </summary>
public static class FirewallHelper
{
    private const string RuleName = "TuneBladePi-AirPlay-inbound-UDP";

    /// <summary>
    /// (Re)create the inbound UDP allow rule. Throws if the user declines the UAC
    /// prompt or the elevated process fails.
    /// </summary>
    public static void AddInboundUdpRule(string? receiverHost = null)
    {
        string exe = Environment.ProcessPath
            ?? Process.GetCurrentProcess().MainModule?.FileName
            ?? throw new InvalidOperationException("Cannot determine the app path.");

        string remoteScope = IPAddress.TryParse((receiverHost ?? "").Trim(), out var ip)
            ? $" remoteip={ip}"
            : "";

        // Delete any stale rule of the same name first, then add a fresh one, in a
        // single elevated shell so the user sees at most one UAC prompt.
        string add =
            $"netsh advfirewall firewall delete rule name=\"{RuleName}\" >nul 2>&1 & " +
            $"netsh advfirewall firewall add rule name=\"{RuleName}\" dir=in action=allow " +
            $"protocol=UDP program=\"{exe}\" enable=yes profile=any{remoteScope}";

        var psi = new ProcessStartInfo("cmd.exe", "/c " + add)
        {
            UseShellExecute = true,   // required for the runas verb
            Verb = "runas",           // UAC elevation
            CreateNoWindow = true,
            WindowStyle = ProcessWindowStyle.Hidden,
        };

        using var proc = Process.Start(psi)
            ?? throw new InvalidOperationException("Failed to launch the elevated helper.");
        proc.WaitForExit();
        if (proc.ExitCode != 0)
            throw new InvalidOperationException($"netsh exited with code {proc.ExitCode}.");
    }
}
