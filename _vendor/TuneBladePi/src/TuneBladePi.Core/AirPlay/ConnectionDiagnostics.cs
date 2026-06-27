using System.Net;
using System.Net.Sockets;

namespace TuneBladePi.Core.AirPlay;

/// <summary>
/// Turns the raw exceptions a failed connect throws (socket jargon, RTSP status
/// codes) into short, actionable French messages for the status line. The
/// technical detail still goes to the activity log via <c>ex.Message</c>; this is
/// only what the user sees. Falls back to the raw message when nothing matches,
/// so the result is never less informative than before.
/// </summary>
public static class FriendlyError
{
    public static string Describe(Exception ex, string host, int port)
    {
        host = string.IsNullOrWhiteSpace(host) ? "?" : host.Trim();

        // A socket failure may be the exception itself or wrapped one level down.
        if ((ex as SocketException ?? ex.InnerException as SocketException) is { } sock)
            return DescribeSocket(sock.SocketErrorCode, host, port);

        switch (ex)
        {
            case OperationCanceledException or TimeoutException:
                return $"Délai de connexion dépassé : {host}:{port} ne répond pas (appareil éteint ou hors réseau ?).";

            case InvalidOperationException:
                string m = ex.Message;
                if (m.Contains("No receiver host", StringComparison.OrdinalIgnoreCase))
                    return "Aucune adresse de receiver n'est configurée.";
                if (m.Contains("Host not found", StringComparison.OrdinalIgnoreCase))
                    return $"Hôte introuvable : « {host} » (vérifiez l'adresse ou le DNS).";
                if (m.Contains("server_port", StringComparison.OrdinalIgnoreCase))
                    return "Le receiver a renvoyé une réponse SETUP invalide.";
                if (TryGetRtspCode(m, out int code))
                    return code == 453
                        ? "Le receiver est occupé : il est déjà utilisé par un autre flux AirPlay."
                        : $"Le receiver a refusé la session (RTSP {code}).";
                break;
        }

        return ex.Message;   // unknown — keep the original detail
    }

    private static string DescribeSocket(SocketError code, string host, int port) => code switch
    {
        SocketError.ConnectionRefused =>
            $"Connexion refusée sur {host}:{port} : shairport-sync n'écoute pas (service arrêté ou mauvais port ?).",
        SocketError.TimedOut =>
            $"Délai dépassé : {host}:{port} ne répond pas (appareil éteint ou hors réseau ?).",
        SocketError.HostNotFound or SocketError.NoData =>
            $"Hôte introuvable : « {host} » (vérifiez l'adresse ou le DNS).",
        SocketError.HostUnreachable or SocketError.NetworkUnreachable =>
            $"Hôte injoignable : {host} n'est pas accessible sur le réseau.",
        SocketError.NetworkDown =>
            "Le réseau est indisponible sur ce PC.",
        SocketError.AccessDenied =>
            "Accès refusé : un pare-feu bloque peut-être la connexion sortante.",
        _ => $"Échec réseau ({code}) vers {host}:{port}.",
    };

    /// <summary>Parse the numeric RTSP status from an "ANNOUNCE failed: 453 …" message.</summary>
    private static bool TryGetRtspCode(string message, out int code)
    {
        code = 0;
        int i = message.IndexOf("failed:", StringComparison.OrdinalIgnoreCase);
        if (i < 0) return false;
        string rest = message[(i + "failed:".Length)..].TrimStart();
        int sp = rest.IndexOf(' ');
        return int.TryParse(sp > 0 ? rest[..sp] : rest, out code);
    }
}

/// <summary>Outcome of a non-streaming connectivity probe.</summary>
public readonly record struct ConnectionTestResult(bool Ok, string Message);

/// <summary>
/// "Test connection" probe: resolve the host and try to open the RTSP TCP port,
/// without standing up a stream. Returns a clear verdict ("Port 5000 fermé",
/// "Hôte injoignable", "OK") so the user can diagnose before connecting.
/// </summary>
public static class ConnectionTester
{
    public static async Task<ConnectionTestResult> TestAsync(
        string host, int port, int timeoutSeconds = 5, CancellationToken ct = default)
    {
        host = (host ?? "").Trim();
        if (host.Length == 0) return new(false, "Aucune adresse de receiver n'est configurée.");
        if (port is <= 0 or > 65535) return new(false, $"Port invalide : {port}.");

        IPAddress ip;
        try { ip = await ResolveAsync(host, timeoutSeconds, ct); }
        catch (Exception ex) { return new(false, FriendlyError.Describe(ex, host, port)); }

        using var socket = new Socket(ip.AddressFamily, SocketType.Stream, ProtocolType.Tcp);
        using var cts = CancellationTokenSource.CreateLinkedTokenSource(ct);
        cts.CancelAfter(TimeSpan.FromSeconds(Math.Max(1, timeoutSeconds)));
        try
        {
            await socket.ConnectAsync(ip, port, cts.Token);
            return new(true, $"OK — {host}:{port} est accessible (port ouvert).");
        }
        catch (OperationCanceledException)
        {
            return new(false, $"Délai dépassé : {host}:{port} ne répond pas (appareil éteint ou hors réseau ?).");
        }
        catch (SocketException ex)
        {
            return new(false, FriendlyError.Describe(ex, host, port));
        }
    }

    private static async Task<IPAddress> ResolveAsync(string host, int timeoutSeconds, CancellationToken ct)
    {
        if (IPAddress.TryParse(host, out var literal)) return literal;

        using var cts = CancellationTokenSource.CreateLinkedTokenSource(ct);
        cts.CancelAfter(TimeSpan.FromSeconds(Math.Max(1, timeoutSeconds)));
        IPAddress[] addresses;
        try { addresses = await Dns.GetHostAddressesAsync(host, cts.Token); }
        catch (Exception ex) when (ex is SocketException or OperationCanceledException)
        {
            throw new InvalidOperationException($"Host not found: {host}");
        }

        return addresses.FirstOrDefault(a => a.AddressFamily == AddressFamily.InterNetwork)
            ?? addresses.FirstOrDefault()
            ?? throw new InvalidOperationException($"Host not found: {host}");
    }
}
