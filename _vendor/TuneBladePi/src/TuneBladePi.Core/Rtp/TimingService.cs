using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;

namespace TuneBladePi.Core.Rtp;

/// <summary>
/// RAOP timing responder. shairport-sync periodically sends NTP-style timing
/// requests to the sender's timing port; the sender must reply so the receiver
/// can estimate clock offset and play in sync. Without this the receiver never
/// starts (or stutters), so it's not optional.
///
/// Request  (type 0xD2): originate transmit timestamp at bytes 24..31.
/// Reply    (type 0xD3): echo that as the "originate" stamp, plus our receive
///                       and transmit stamps. 32 bytes total.
/// </summary>
public sealed class TimingService : IDisposable
{
    private UdpClient? _udp;
    private Thread? _thread;
    private volatile bool _running;

    /// <summary>The local UDP port we bound to (announced to the receiver in SETUP).</summary>
    public int LocalPort { get; private set; }

    /// <summary>Number of timing requests received from the receiver (diagnostics).</summary>
    public int RequestsReceived;
    /// <summary>Number of timing replies sent back (diagnostics).</summary>
    public int RepliesSent;
    /// <summary>UTC time of the most recent valid timing request (link-liveness watchdog).</summary>
    public DateTime LastRequestUtc { get; private set; } = DateTime.MinValue;
    /// <summary>Optional diagnostic log sink.</summary>
    public Action<string>? Log;

    public void Start()
    {
        if (_running) return;
        _udp = new UdpClient(0, AddressFamily.InterNetwork);   // ephemeral port
        LocalPort = ((IPEndPoint)_udp.Client.LocalEndPoint!).Port;
        _running = true;
        _thread = new Thread(Loop) { IsBackground = true, Name = "RaopTiming" };
        _thread.Start();
    }

    private void Loop()
    {
        var any = new IPEndPoint(IPAddress.Any, 0);
        var reply = new byte[32];

        while (_running && _udp is not null)
        {
            byte[] req;
            try { req = _udp.Receive(ref any); }
            catch { break; }   // socket closed on Stop()

            ulong receiveTime = NtpTime.Now();
            Interlocked.Increment(ref RequestsReceived);
            LastRequestUtc = DateTime.UtcNow;
            if (req.Length < 32 || (req[1] & 0x7F) != 0x52)            // 0x52 = timing request
            {
                Log?.Invoke($"timing: ignored {req.Length}B type=0x{(req.Length > 1 ? req[1] : 0):X2}");
                continue;
            }

            Array.Clear(reply, 0, reply.Length);
            reply[0] = 0x80;
            reply[1] = 0xD3;                                           // timing reply, marker set
            BinaryPrimitives.WriteUInt16BigEndian(reply.AsSpan(2, 2), 0x0007);
            // originate = the request's transmit timestamp (its bytes 24..31)
            Array.Copy(req, 24, reply, 8, 8);
            NtpTime.WriteBigEndian(reply.AsSpan(16, 8), receiveTime);  // receive time
            NtpTime.WriteBigEndian(reply.AsSpan(24, 8), NtpTime.Now()); // transmit time

            try { _udp.Send(reply, reply.Length, any); Interlocked.Increment(ref RepliesSent); }
            catch (Exception ex) { Log?.Invoke($"timing: send failed {ex.Message}"); }
        }
    }

    public void Stop()
    {
        _running = false;
        _udp?.Close();
        _thread?.Join(300);
        _udp?.Dispose();
        _udp = null;
        _thread = null;
    }

    public void Dispose() => Stop();
}
