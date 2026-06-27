namespace TuneBladePi.Core.Rtsp;

/// <summary>A parsed RTSP response: status line + headers + optional body.</summary>
public sealed class RtspResponse
{
    public int StatusCode { get; init; }
    public string StatusText { get; init; } = "";
    public IReadOnlyDictionary<string, string> Headers { get; init; }
        = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
    public string Body { get; init; } = "";

    public bool IsSuccess => StatusCode is >= 200 and < 300;

    public string? Header(string name) => Headers.TryGetValue(name, out var v) ? v : null;

    /// <summary>
    /// Parse the head of an RTSP response — the status line and headers, already
    /// split off at the blank line — into a structured response. The body is passed
    /// in separately because the transport reads it by Content-Length. Pure and
    /// stream-free so the wire format can be unit-tested directly.
    /// </summary>
    public static RtspResponse Parse(string headerText, string body = "")
    {
        var lines = headerText.Split("\r\n", StringSplitOptions.RemoveEmptyEntries);

        int status = 0; string statusText = "";
        if (lines.Length > 0)
        {
            var parts = lines[0].Split(' ', 3);   // "RTSP/1.0 200 OK"
            if (parts.Length >= 2) int.TryParse(parts[1], out status);
            if (parts.Length >= 3) statusText = parts[2];
        }

        var headers = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
        for (int i = 1; i < lines.Length; i++)
        {
            int colon = lines[i].IndexOf(':');
            if (colon > 0)
                headers[lines[i][..colon].Trim()] = lines[i][(colon + 1)..].Trim();
        }

        return new RtspResponse
        {
            StatusCode = status,
            StatusText = statusText,
            Headers = headers,
            Body = body,
        };
    }

    /// <summary>
    /// Pulls a numeric field like "server_port=6000" out of the Transport header.
    /// Returns null if absent.
    /// </summary>
    public int? TransportField(string key)
    {
        var transport = Header("Transport");
        if (transport is null) return null;
        foreach (var part in transport.Split(';'))
        {
            var kv = part.Split('=', 2);
            if (kv.Length == 2 && kv[0].Trim().Equals(key, StringComparison.OrdinalIgnoreCase)
                && int.TryParse(kv[1].Trim(), out var val))
                return val;
        }
        return null;
    }
}
