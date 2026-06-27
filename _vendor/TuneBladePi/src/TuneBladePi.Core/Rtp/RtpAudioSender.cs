using System.Buffers.Binary;
using System.Diagnostics;
using System.Net;
using System.Net.Sockets;
using TuneBladePi.Core.Audio;

namespace TuneBladePi.Core.Rtp;

/// <summary>
/// The RAOP audio data path: a paced background loop that pulls fixed-size PCM
/// frames from an <see cref="IAudioSource"/>, ALAC-encodes them, wraps them in
/// an RTP packet and sends them over UDP to the receiver's audio port.
///
/// RTP audio packet (12-byte header + ALAC payload):
///   byte 0     : 0x80                 (RTP v2)
///   byte 1     : 0x60 / 0xE0          (PT 96; marker bit set on the very first)
///   bytes 2-3  : sequence number      (big-endian, +1 per packet)
///   bytes 4-7  : RTP timestamp        (big-endian, += framesPerPacket)
///   bytes 8-11 : SSRC
/// </summary>
public sealed class RtpAudioSender : IDisposable
{
    private readonly IAudioSource _source;
    private readonly int _framesPerPacket;
    private readonly int _channels;
    private readonly int _sampleRate;
    private readonly uint _ssrc;

    private readonly UdpClient _udp = new();
    private IPEndPoint? _dest;
    private Thread? _thread;
    private volatile bool _running;

    private ushort _seq;
    private uint _rtpTimestamp;
    private readonly object _clockGate = new();

    private volatile bool _paused;
    private volatile bool _resumeMarker;

    // ---- Resend ring buffer (§2.2) ----------------------------------------
    // Keep the last N audio packets (indexed by sequence number) so the control
    // channel can answer the receiver's retransmit requests. On a loaded Wi-Fi
    // link this is the single biggest lever against audible drop-outs.
    private const int ResendRingSize = 1024;   // power of two; ≈8 s at ~125 pkt/s
    private readonly byte[][] _ring;
    private readonly int[] _ringLen;
    private readonly int[] _ringSeq;           // sequence stored in each slot, -1 = empty
    private readonly object _ringGate = new();

    public RtpAudioSender(IAudioSource source, int framesPerPacket, int sampleRate, int channels, uint ssrc)
    {
        _source = source;
        _framesPerPacket = framesPerPacket;
        _sampleRate = sampleRate;
        _channels = channels;
        _ssrc = ssrc;

        int maxPacket = 12 + AlacEncoder.MaxFrameSize(framesPerPacket, channels);
        _ring = new byte[ResendRingSize][];
        _ringLen = new int[ResendRingSize];
        _ringSeq = new int[ResendRingSize];
        for (int i = 0; i < ResendRingSize; i++)
        {
            _ring[i] = new byte[maxPacket];
            _ringSeq[i] = -1;
        }
    }

    /// <summary>The next sequence number that will be sent (the RECORD seq seed).</summary>
    public ushort InitialSequence { get; private set; }

    /// <summary>The RTP timestamp seed announced in RECORD's RTP-Info.</summary>
    public uint InitialTimestamp { get; private set; }

    /// <summary>Most recently sent RTP timestamp (for the sync packets).</summary>
    public uint CurrentTimestamp { get { lock (_clockGate) return _rtpTimestamp; } }

    /// <summary>Sequence number of the next packet to send (for a FLUSH's RTP-Info).</summary>
    public ushort NextSequence { get { lock (_clockGate) return _seq; } }

    /// <summary>True while transmission is paused (RTP clock frozen, socket kept open).</summary>
    public bool IsPaused => _paused;

    private long _packetsSent;

    /// <summary>
    /// Total audio packets sent (diagnostics / stats). Written on the audio thread
    /// and read on the UI thread, so the access is interlocked to avoid torn reads
    /// of the 64-bit value on 32-bit runtimes.
    /// </summary>
    public long PacketsSent => Interlocked.Read(ref _packetsSent);

    // Most recent normalised peak levels (0..1) for the left/right channels.
    private volatile float _peakL;
    private volatile float _peakR;

    /// <summary>Most recent per-channel peak levels in 0..1, for a VU meter.</summary>
    public (float Left, float Right) PeakLevels => (_peakL, _peakR);

    public void Start(IPAddress host, int audioPort, ushort startSeq, uint startTimestamp)
    {
        if (_running) return;
        _dest = new IPEndPoint(host, audioPort);
        _seq = InitialSequence = startSeq;
        _rtpTimestamp = InitialTimestamp = startTimestamp;
        _running = true;
        _thread = new Thread(PumpLoop) { IsBackground = true, Name = "RtpAudioSender", Priority = ThreadPriority.AboveNormal };
        _thread.Start();
    }

    private void PumpLoop()
    {
        int sampleCount = _framesPerPacket * _channels;
        var pcm = new short[sampleCount];
        var alac = new byte[AlacEncoder.MaxFrameSize(_framesPerPacket, _channels)];
        var packet = new byte[12 + alac.Length];

        // Fixed header bytes that never change.
        packet[0] = 0x80;
        BinaryPrimitives.WriteUInt32BigEndian(packet.AsSpan(8, 4), _ssrc);

        double packetSeconds = (double)_framesPerPacket / _sampleRate;
        long ticksPerPacket = (long)(packetSeconds * Stopwatch.Frequency);
        long nextTick = Stopwatch.GetTimestamp();
        bool first = true;

        while (_running)
        {
            // Always drain the source so the capture buffer can't overflow, and so
            // the VU levels stay live even when paused (silence detection reads them).
            _source.ReadPcm16(pcm, 0, sampleCount);
            (_peakL, _peakR) = ComputePeaks(pcm, sampleCount, _channels, _peakL, _peakR);

            // While paused we freeze the RTP clock and stop transmitting; the
            // receiver was flushed and waits. Pacing below still runs so the loop
            // keeps ticking at the audio rate and resume is seamless.
            if (!_paused)
            {
                int alacLen = AlacEncoder.Encode(pcm, _framesPerPacket, _channels, alac);

                ushort seq; uint ts;
                lock (_clockGate) { seq = _seq; ts = _rtpTimestamp; }

                // Marker bit on the very first packet and on the first after a resume.
                packet[1] = (byte)(first || _resumeMarker ? 0xE0 : 0x60);
                BinaryPrimitives.WriteUInt16BigEndian(packet.AsSpan(2, 2), seq);
                BinaryPrimitives.WriteUInt32BigEndian(packet.AsSpan(4, 4), ts);
                Buffer.BlockCopy(alac, 0, packet, 12, alacLen);

                // Cache before sending so a retransmit can replay the exact bytes.
                StoreForResend(seq, packet, 12 + alacLen);

                try { _udp.Send(packet, 12 + alacLen, _dest); }
                catch (SocketException) { /* transient; keep the clock advancing */ }

                first = false;
                _resumeMarker = false;
                Interlocked.Increment(ref _packetsSent);
                lock (_clockGate) { _seq++; _rtpTimestamp += (uint)_framesPerPacket; }
            }

            // Pace to the audio clock with an absolute next-deadline (no drift).
            nextTick += ticksPerPacket;
            long now = Stopwatch.GetTimestamp();
            long waitTicks = nextTick - now;
            if (waitTicks > 0)
            {
                int ms = (int)(waitTicks * 1000 / Stopwatch.Frequency);
                if (ms > 1) Thread.Sleep(ms - 1);
                while (Stopwatch.GetTimestamp() < nextTick) Thread.SpinWait(50);
            }
            else if (waitTicks < -ticksPerPacket * 4)
            {
                nextTick = now;   // we fell badly behind; resync rather than burst
            }
        }
    }

    /// <summary>
    /// Peak detection with a fast attack / slow release so the meter looks natural.
    /// Pure helper: scans <paramref name="count"/> interleaved samples of
    /// <paramref name="pcm"/> and folds the block peak into the previous smoothed
    /// level. A louder peak is taken instantly (attack); a quieter one decays toward
    /// the target (release). For mono both channels mirror the same value.
    /// </summary>
    internal static (float Left, float Right) ComputePeaks(
        short[] pcm, int count, int channels, float prevL, float prevR)
    {
        int maxL = 0, maxR = 0;
        if (channels >= 2)
        {
            for (int i = 0; i + 1 < count; i += 2)
            {
                int l = Math.Abs((int)pcm[i]);
                int r = Math.Abs((int)pcm[i + 1]);
                if (l > maxL) maxL = l;
                if (r > maxR) maxR = r;
            }
        }
        else
        {
            for (int i = 0; i < count; i++)
            {
                int v = Math.Abs((int)pcm[i]);
                if (v > maxL) maxL = v;
            }
            maxR = maxL;
        }

        float targetL = maxL / 32768f;
        float targetR = maxR / 32768f;
        const float release = 0.20f;   // decay toward target when quieter
        float newL = targetL >= prevL ? targetL : prevL + (targetL - prevL) * release;
        float newR = targetR >= prevR ? targetR : prevR + (targetR - prevR) * release;
        return (newL, newR);
    }

    /// <summary>Cache a just-sent packet for possible retransmission. Audio-thread side.</summary>
    private void StoreForResend(ushort seq, byte[] packet, int length)
    {
        int idx = seq & (ResendRingSize - 1);
        lock (_ringGate)
        {
            Buffer.BlockCopy(packet, 0, _ring[idx], 0, length);
            _ringLen[idx] = length;
            _ringSeq[idx] = seq;
        }
    }

    /// <summary>
    /// Copy the previously-sent audio packet whose sequence number is
    /// <paramref name="seq"/> into <paramref name="dest"/> for retransmission.
    /// Returns the byte count, or 0 if that packet is no longer buffered (too old or
    /// never sent). Called from the control-channel receive loop.
    /// </summary>
    public int TryCopyPacket(ushort seq, Span<byte> dest)
    {
        int idx = seq & (ResendRingSize - 1);
        lock (_ringGate)
        {
            if (_ringSeq[idx] != seq) return 0;
            int len = _ringLen[idx];
            if (len <= 0 || len > dest.Length) return 0;
            _ring[idx].AsSpan(0, len).CopyTo(dest);
            return len;
        }
    }

    /// <summary>Halt transmission and freeze the RTP clock without closing the socket.</summary>
    public void Pause() => _paused = true;

    /// <summary>Resume transmission; the next packet carries the RTP marker bit.</summary>
    public void Resume()
    {
        if (!_paused) return;
        _resumeMarker = true;
        _paused = false;
    }

    public void Stop()
    {
        _running = false;
        _thread?.Join(500);
        _thread = null;
    }

    public void Dispose()
    {
        Stop();
        _udp.Dispose();
    }
}
