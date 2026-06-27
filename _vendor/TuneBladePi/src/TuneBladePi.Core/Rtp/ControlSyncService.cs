using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;

namespace TuneBladePi.Core.Rtp;

/// <summary>
/// RAOP control channel. Sends periodic "sync" packets (≈ every second, plus one
/// immediately after RECORD) telling the receiver how the RTP timestamp clock
/// maps onto wall-clock NTP time, offset by the playback latency. This lets the
/// receiver schedule each audio packet at the right moment.
///
/// Sync packet (20 bytes):
///   byte 0    : 0x80 / 0x90   (0x90 = "first"/marker on the initial sync)
///   byte 1    : 0xD4          (sync, payload type 84 with marker)
///   bytes 2-3 : 0x0007
///   bytes 4-7 : "now" RTP timestamp minus latency  (the play point)
///   bytes 8-15: NTP time of that timestamp
///   bytes 16-19: current RTP timestamp
///
/// The receiver also uses this channel to ask for retransmits (§2.2): when a UDP
/// audio packet is lost on Wi-Fi it sends a resend request (type 0x55) with the
/// first missing sequence number and a count; we replay those packets from the
/// sender's ring buffer wrapped in a 0x56 "resent audio" header, which lets
/// shairport-sync fill the gap instead of glitching.
/// </summary>
public sealed class ControlSyncService : IDisposable
{
    private readonly RtpAudioSender _audio;
    private readonly int _latencySamples;
    private readonly object _gate = new();

    private UdpClient? _udp;
    private IPEndPoint? _dest;
    private System.Threading.Timer? _timer;
    private bool _firstSent;

    private CancellationTokenSource? _cts;
    private long _resends;
    // Reused only by the single receive-loop thread: 4-byte resend header + packet.
    private readonly byte[] _resendBuf = new byte[2048];

    /// <summary>Audio packets retransmitted in response to receiver resend requests.</summary>
    public long ResendsSent => Interlocked.Read(ref _resends);

    /// <summary>Local UDP port (announced to the receiver in SETUP).</summary>
    public int LocalPort { get; private set; }

    public ControlSyncService(RtpAudioSender audio, int latencySamples)
    {
        _audio = audio;
        _latencySamples = latencySamples;
    }

    /// <summary>
    /// Bind the local UDP socket so <see cref="LocalPort"/> is known. Must be
    /// called before SETUP, because that port is announced to the receiver.
    /// </summary>
    public void Bind()
    {
        lock (_gate)
        {
            _udp = new UdpClient(0, AddressFamily.InterNetwork);
            LocalPort = ((IPEndPoint)_udp.Client.LocalEndPoint!).Port;
        }
    }

    /// <summary>
    /// Start sending sync packets to the receiver's control port (learned from
    /// the SETUP response). <see cref="Bind"/> must have been called first.
    /// </summary>
    public void Begin(IPAddress host, int controlPort)
    {
        lock (_gate)
        {
            if (_udp is null) Bind();
            _dest = new IPEndPoint(host, controlPort);
            _firstSent = false;
            // Immediate first sync, then once per second.
            _timer = new System.Threading.Timer(_ => SendSync(), null, TimeSpan.Zero, TimeSpan.FromSeconds(1));

            // Listen on the same socket for the receiver's retransmit requests (§2.2).
            _cts = new CancellationTokenSource();
            var token = _cts.Token;
            _ = Task.Run(() => ReceiveLoopAsync(token));
        }
    }

    private void SendSync()
    {
        UdpClient? udp; IPEndPoint? dest; bool first;
        lock (_gate)
        {
            udp = _udp; dest = _dest;
            first = !_firstSent;
            _firstSent = true;
        }
        if (udp is null || dest is null) return;

        uint nowRtp = _audio.CurrentTimestamp;
        uint playRtp = nowRtp - (uint)_latencySamples;

        var p = new byte[20];
        p[0] = (byte)(first ? 0x90 : 0x80);
        p[1] = 0xD4;
        BinaryPrimitives.WriteUInt16BigEndian(p.AsSpan(2, 2), 0x0007);
        BinaryPrimitives.WriteUInt32BigEndian(p.AsSpan(4, 4), playRtp);
        NtpTime.WriteBigEndian(p.AsSpan(8, 8), NtpTime.Now());
        BinaryPrimitives.WriteUInt32BigEndian(p.AsSpan(16, 4), nowRtp);

        try { udp.Send(p, p.Length, dest); } catch { /* ignore */ }
    }

    /// <summary>
    /// Receive loop for the control channel. The receiver sends retransmit requests
    /// here when it drops a UDP audio packet; we answer them from the sender's ring
    /// buffer. Runs on a pool thread for the lifetime of one <see cref="Begin"/> session.
    /// </summary>
    private async Task ReceiveLoopAsync(CancellationToken ct)
    {
        UdpClient? udp; IPEndPoint? dest;
        lock (_gate) { udp = _udp; dest = _dest; }
        if (udp is null || dest is null) return;

        while (!ct.IsCancellationRequested)
        {
            UdpReceiveResult res;
            try
            {
                res = await udp.ReceiveAsync(ct).ConfigureAwait(false);
            }
            catch (OperationCanceledException) { break; }   // Stop() cancelled us
            catch (ObjectDisposedException) { break; }       // socket closed under us
            catch (SocketException) { continue; }            // transient (e.g. ICMP unreachable)
            HandleControlPacket(udp, dest, res.Buffer);
        }
    }

    /// <summary>
    /// Parse one inbound control packet. The only kind we act on is a resend request:
    ///   0x80 0xD5 [ctrlSeq:2] [firstMissed:2] [count:2]
    /// (0xD5 = payload type 85 with the RTP marker bit). Everything else is ignored.
    /// </summary>
    private void HandleControlPacket(UdpClient udp, IPEndPoint dest, byte[] pkt)
    {
        if (pkt.Length < 8 || pkt[0] != 0x80 || pkt[1] != 0xD5) return;

        ushort firstMissed = BinaryPrimitives.ReadUInt16BigEndian(pkt.AsSpan(4, 2));
        int count = BinaryPrimitives.ReadUInt16BigEndian(pkt.AsSpan(6, 2));
        if (count <= 0) return;
        if (count > 256) count = 256;   // bound the work per request

        SendResends(udp, dest, firstMissed, count);
    }

    /// <summary>
    /// Replay <paramref name="count"/> cached audio packets starting at sequence
    /// <paramref name="firstSeq"/>, each wrapped in a 4-byte "resent audio" header:
    ///   0x80 0xD6 [seq:2] &lt;original RTP audio packet&gt;
    /// Packets no longer in the ring (too old) are silently skipped. Single-threaded:
    /// only the receive loop calls this, so the shared <see cref="_resendBuf"/> is safe.
    /// </summary>
    private void SendResends(UdpClient udp, IPEndPoint dest, ushort firstSeq, int count)
    {
        for (int i = 0; i < count; i++)
        {
            ushort seq = (ushort)(firstSeq + i);
            int n = _audio.TryCopyPacket(seq, _resendBuf.AsSpan(4));
            if (n == 0) continue;   // not (or no longer) buffered

            _resendBuf[0] = 0x80;
            _resendBuf[1] = 0xD6;   // resent audio (payload type 86 + marker)
            BinaryPrimitives.WriteUInt16BigEndian(_resendBuf.AsSpan(2, 2), seq);

            try { udp.Client.SendTo(_resendBuf, 0, 4 + n, SocketFlags.None, dest); }
            catch { /* ignore; the receiver will re-request if still needed */ }
            Interlocked.Increment(ref _resends);
        }
    }

    public void Stop()
    {
        lock (_gate)
        {
            _cts?.Cancel();
            _cts?.Dispose();
            _cts = null;
            _timer?.Dispose();
            _timer = null;
            _udp?.Dispose();
            _udp = null;
        }
    }

    public void Dispose() => Stop();
}
