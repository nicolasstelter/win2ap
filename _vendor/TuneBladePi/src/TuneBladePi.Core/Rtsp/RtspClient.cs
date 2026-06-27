using System.Globalization;
using System.Net;
using System.Net.Sockets;
using System.Text;

namespace TuneBladePi.Core.Rtsp;

/// <summary>
/// A minimal RAOP (AirPlay 1) RTSP client over TCP. Drives the unencrypted
/// handshake shairport-sync expects:
///   OPTIONS → ANNOUNCE (SDP) → SETUP (negotiate UDP ports) → RECORD →
///   SET_PARAMETER (volume) … and TEARDOWN at the end.
///
/// "Unencrypted" means the ANNOUNCE SDP omits the rsaaeskey/aesiv lines, so the
/// audio is sent as plain ALAC. This is the simplest path that shairport-sync
/// accepts and the right first milestone.
/// </summary>
public sealed class RtspClient : IDisposable
{
    private readonly string _host;
    private readonly int _port;

    private TcpClient? _tcp;
    private NetworkStream? _stream;
    private int _cseq;
    private readonly SemaphoreSlim _sendGate = new(1, 1);

    /// <summary>Handshake/connect timeout. Kept short so a dead Pi fails fast.</summary>
    public TimeSpan ConnectTimeout { get; set; } = TimeSpan.FromSeconds(5);
    /// <summary>Per-request response timeout (guards against a wedged receiver).</summary>
    public TimeSpan RequestTimeout { get; set; } = TimeSpan.FromSeconds(10);

    // Identifiers a real iTunes/AirPlay sender includes on every request.
    private readonly string _clientInstance;
    private readonly string _dacpId;
    private readonly int _activeRemote;
    private readonly string _sessionId;

    public string? RtspSession { get; private set; }
    public IPAddress LocalAddress { get; private set; } = IPAddress.Loopback;

    public RtspClient(string host, int port)
    {
        _host = host;
        _port = port;

        var rng = Random.Shared;
        _clientInstance = RandomHex(rng, 8);
        _dacpId = RandomHex(rng, 8);
        _activeRemote = rng.Next(1, int.MaxValue);
        _sessionId = rng.Next(1, int.MaxValue).ToString(CultureInfo.InvariantCulture);
    }

    public async Task ConnectAsync(CancellationToken ct = default)
    {
        _tcp = new TcpClient();
        using var cts = CancellationTokenSource.CreateLinkedTokenSource(ct);
        cts.CancelAfter(ConnectTimeout);
        try
        {
            await _tcp.ConnectAsync(IPAddress.Parse(_host), _port, cts.Token);
        }
        catch (OperationCanceledException) when (!ct.IsCancellationRequested)
        {
            throw new TimeoutException(
                $"Connection to {_host}:{_port} timed out after {ConnectTimeout.TotalSeconds:0}s.");
        }
        _stream = _tcp.GetStream();
        LocalAddress = ((IPEndPoint)_tcp.Client.LocalEndPoint!).Address;
    }

    private string Url => $"rtsp://{LocalAddress}/{_sessionId}";

    public Task<RtspResponse> OptionsAsync(CancellationToken ct = default)
        => SendAsync("OPTIONS", "*", headers: null, body: null, ct);

    /// <summary>
    /// AirPlay 2 receivers (Apple TV, Sonos One, …) require this dummy
    /// challenge before OPTIONS/ANNOUNCE. Body is 0x01 + 32 zero bytes; the
    /// 1076-byte response is ignored. Harmless on most AirPlay 1 receivers.
    /// </summary>
    public Task<RtspResponse> AuthSetupAsync(CancellationToken ct = default)
    {
        var body = new byte[33];
        body[0] = 0x01;
        var headers = new Dictionary<string, string> { ["Content-Type"] = "application/octet-stream" };
        return SendRawAsync("POST", "/auth-setup", headers, body, ct);
    }

    /// <summary>ANNOUNCE with an unencrypted ALAC SDP body.</summary>
    public Task<RtspResponse> AnnounceAsync(int sampleRate, int framesPerPacket, CancellationToken ct = default)
    {
        // fmtp fields: payloadType frameLength compatVer bitDepth pb mb kb
        //              channels maxRun maxFrameBytes avgBitRate sampleRate
        string sdp =
            "v=0\r\n" +
            $"o=iTunes {_sessionId} 0 IN IP4 {LocalAddress}\r\n" +
            "s=iTunes\r\n" +
            $"c=IN IP4 {_host}\r\n" +
            "t=0 0\r\n" +
            "m=audio 0 RTP/AVP 96\r\n" +
            "a=rtpmap:96 AppleLossless\r\n" +
            $"a=fmtp:96 {framesPerPacket} 0 16 40 10 14 2 255 0 0 {sampleRate}\r\n";

        var headers = new Dictionary<string, string> { ["Content-Type"] = "application/sdp" };
        return SendAsync("ANNOUNCE", Url, headers, sdp, ct);
    }

    /// <summary>SETUP: tell the receiver our control/timing ports, learn its ports back.</summary>
    public Task<RtspResponse> SetupAsync(int controlPort, int timingPort, CancellationToken ct = default)
    {
        var headers = new Dictionary<string, string>
        {
            ["Transport"] =
                "RTP/AVP/UDP;unicast;interleaved=0;mode=record;" +
                $"control_port={controlPort};timing_port={timingPort}",
        };
        return SendAsync("SETUP", Url, headers, null, ct);
    }

    public Task<RtspResponse> RecordAsync(ushort startSeq, uint startTimestamp, int latencySamples, CancellationToken ct = default)
    {
        var headers = new Dictionary<string, string>
        {
            ["Range"] = "npt=0-",
            ["RTP-Info"] = $"seq={startSeq};rtptime={startTimestamp}",
        };
        if (RtspSession is not null) headers["Session"] = RtspSession;
        return SendAsync("RECORD", Url, headers, null, ct);
    }

    /// <summary>
    /// FLUSH: ask the receiver to drop buffered audio from <paramref name="nextSeq"/>
    /// onward and pause. Sent when playback pauses; shairport-sync emits an "ssnc/pfls"
    /// to its metadata consumers (the Pi's display) and resumes on the next audio.
    /// </summary>
    public Task<RtspResponse> FlushAsync(ushort nextSeq, uint rtptime, CancellationToken ct = default)
    {
        var headers = new Dictionary<string, string>
        {
            ["RTP-Info"] = $"seq={nextSeq};rtptime={rtptime}",
        };
        if (RtspSession is not null) headers["Session"] = RtspSession;
        return SendAsync("FLUSH", Url, headers, null, ct);
    }

    /// <summary>Volume on the AirPlay dB scale (0 loud … -30 quiet, -144 mute).</summary>
    public Task<RtspResponse> SetVolumeAsync(double db, CancellationToken ct = default)
    {
        string body = $"volume: {db.ToString("0.0######", CultureInfo.InvariantCulture)}\r\n";
        var headers = new Dictionary<string, string> { ["Content-Type"] = "text/parameters" };
        if (RtspSession is not null) headers["Session"] = RtspSession;
        return SendAsync("SET_PARAMETER", Url, headers, body, ct);
    }

    public Task<RtspResponse> TeardownAsync(CancellationToken ct = default)
    {
        var headers = new Dictionary<string, string>();
        if (RtspSession is not null) headers["Session"] = RtspSession;
        return SendAsync("TEARDOWN", Url, headers, null, ct);
    }

    /// <summary>
    /// Pushes track metadata (title/artist/album) as a DMAP-tagged SET_PARAMETER.
    /// shairport-sync forwards these as core/minm, core/asar, core/asal.
    /// </summary>
    public Task<RtspResponse> SendMetadataAsync(string title, string artist, string album, CancellationToken ct = default)
    {
        byte[] body = DmapWriter.BuildMetadata(title, artist, album);
        var headers = new Dictionary<string, string>
        {
            ["Content-Type"] = "application/x-dmap-tagged",
            ["RTP-Info"] = $"rtptime={_lastProgressRtp}",
        };
        if (RtspSession is not null) headers["Session"] = RtspSession;
        return SendRawAsync("SET_PARAMETER", Url, headers, body, ct);
    }

    /// <summary>Pushes cover art (JPEG/PNG bytes). shairport forwards it as ssnc/PICT.</summary>
    public Task<RtspResponse> SendArtworkAsync(byte[] image, string contentType, CancellationToken ct = default)
    {
        var headers = new Dictionary<string, string>
        {
            ["Content-Type"] = contentType,
            ["RTP-Info"] = $"rtptime={_lastProgressRtp}",
        };
        if (RtspSession is not null) headers["Session"] = RtspSession;
        return SendRawAsync("SET_PARAMETER", Url, headers, image, ct);
    }

    /// <summary>
    /// Pushes playback progress as RTP timestamps "start/current/end".
    /// shairport forwards it as ssnc/prgr.
    /// </summary>
    public Task<RtspResponse> SendProgressAsync(uint start, uint current, uint end, CancellationToken ct = default)
    {
        _lastProgressRtp = current;
        string body = $"progress: {start}/{current}/{end}\r\n";
        var headers = new Dictionary<string, string> { ["Content-Type"] = "text/parameters" };
        if (RtspSession is not null) headers["Session"] = RtspSession;
        return SendRawAsync("SET_PARAMETER", Url, headers, Encoding.UTF8.GetBytes(body), ct);
    }

    private uint _lastProgressRtp;

    private Task<RtspResponse> SendAsync(
        string method, string uri, Dictionary<string, string>? headers, string? body, CancellationToken ct)
        => SendRawAsync(method, uri, headers, body is null ? null : Encoding.UTF8.GetBytes(body), ct);

    private async Task<RtspResponse> SendRawAsync(
        string method, string uri, Dictionary<string, string>? headers, byte[]? body, CancellationToken ct)
    {
        if (_stream is null) throw new InvalidOperationException("RTSP not connected.");

        // Serialize: request + its response must complete atomically on the
        // single TCP stream, since metadata pushes come from a different thread.
        await _sendGate.WaitAsync(ct);
        try
        {
            var sb = new StringBuilder();
            sb.Append($"{method} {uri} RTSP/1.0\r\n");
            sb.Append($"CSeq: {++_cseq}\r\n");
            sb.Append("User-Agent: iTunes/12.9.5 (Windows; N;)\r\n");
            sb.Append($"Client-Instance: {_clientInstance}\r\n");
            sb.Append($"DACP-ID: {_dacpId}\r\n");
            sb.Append($"Active-Remote: {_activeRemote}\r\n");

            byte[] bodyBytes = body ?? [];
            if (headers is not null)
                foreach (var (k, v) in headers)
                    sb.Append($"{k}: {v}\r\n");
            if (bodyBytes.Length > 0)
                sb.Append($"Content-Length: {bodyBytes.Length}\r\n");
            sb.Append("\r\n");

            byte[] head = Encoding.UTF8.GetBytes(sb.ToString());
            using var cts = CancellationTokenSource.CreateLinkedTokenSource(ct);
            cts.CancelAfter(RequestTimeout);
            var rct = cts.Token;

            await _stream.WriteAsync(head, rct);
            if (bodyBytes.Length > 0)
                await _stream.WriteAsync(bodyBytes, rct);
            await _stream.FlushAsync(rct);

            RtspResponse response;
            try
            {
                response = await ReadResponseAsync(rct);
            }
            catch (OperationCanceledException) when (!ct.IsCancellationRequested)
            {
                throw new TimeoutException($"{method}: no response within {RequestTimeout.TotalSeconds:0}s.");
            }
            if (response.Header("Session") is { } session)
                RtspSession = session.Split(';')[0].Trim();
            return response;
        }
        finally
        {
            _sendGate.Release();
        }
    }

    private async Task<RtspResponse> ReadResponseAsync(CancellationToken ct)
    {
        // Read headers up to the blank line, then the body by Content-Length.
        var headerBytes = new List<byte>(512);
        var one = new byte[1];
        int matched = 0;                        // tracks the \r\n\r\n terminator
        while (matched < 4)
        {
            int n = await _stream!.ReadAsync(one, ct);
            if (n == 0) throw new IOException("RTSP connection closed by receiver.");
            byte b = one[0];
            headerBytes.Add(b);
            matched = b switch
            {
                (byte)'\r' when matched is 0 or 2 => matched + 1,
                (byte)'\n' when matched is 1 or 3 => matched + 1,
                _ => 0,
            };
        }

        // Status line + headers are parsed by the stream-free RtspResponse.Parse;
        // here we only own the transport (reading the body by Content-Length).
        string headerText = Encoding.UTF8.GetString(headerBytes.ToArray());
        var head = RtspResponse.Parse(headerText);

        if (head.Header("Content-Length") is not { } clRaw
            || !int.TryParse(clRaw, out var cl) || cl <= 0)
            return head;

        var bodyBuf = new byte[cl];
        int read = 0;
        while (read < cl)
        {
            int n = await _stream!.ReadAsync(bodyBuf.AsMemory(read, cl - read), ct);
            if (n == 0) break;
            read += n;
        }

        return new RtspResponse
        {
            StatusCode = head.StatusCode,
            StatusText = head.StatusText,
            Headers = head.Headers,
            Body = Encoding.UTF8.GetString(bodyBuf, 0, read),
        };
    }

    private static string RandomHex(Random rng, int bytes)
    {
        var b = new byte[bytes];
        rng.NextBytes(b);
        return Convert.ToHexString(b);
    }

    public void Dispose()
    {
        _stream?.Dispose();
        _tcp?.Dispose();
    }
}
