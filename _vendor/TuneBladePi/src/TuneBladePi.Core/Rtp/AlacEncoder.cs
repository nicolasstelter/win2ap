namespace TuneBladePi.Core.Rtp;

/// <summary>
/// Produces "uncompressed" Apple Lossless (ALAC) frames for RAOP. A real
/// lossless compressor is unnecessary: shairport-sync's ALAC decoder accepts
/// frames that carry the PCM verbatim with the ALAC "uncompressed" flag set,
/// which is exactly what minimal AirPlay senders emit. This keeps the hot path
/// allocation-free and trivially correct.
///
/// Frame layout for 16-bit stereo (this is the canonical RAOP sender bitstream):
///   3 bits : element tag        = 1
///   4 bits : (unused)           = 0
///   8 bits : (unused)           = 0
///   4 bits : (unused)           = 0
///   1 bit  : 32-bit-length flag = 0
///   2 bits : (unused)           = 0
///   1 bit  : "uncompressed"     = 1
///   per sample frame: 16-bit L (big-endian), 16-bit R (big-endian)
///   3 bits : end tag            = 7
/// </summary>
public static class AlacEncoder
{
    /// <summary>Worst-case encoded size for a frame, in bytes.</summary>
    public static int MaxFrameSize(int framesPerPacket, int channels)
        => (framesPerPacket * channels * 16 + 32) / 8 + 8;

    /// <summary>
    /// Encodes <paramref name="sampleFrames"/> interleaved S16 frames from
    /// <paramref name="pcm"/> into <paramref name="output"/>. Returns the number
    /// of bytes written.
    /// </summary>
    public static int Encode(short[] pcm, int sampleFrames, int channels, byte[] output)
    {
        var w = new BitWriter(output);

        w.Write(1, 3);   // element tag
        w.Write(0, 4);
        w.Write(0, 8);
        w.Write(0, 4);
        w.Write(0, 1);   // not a 32-bit frame length
        w.Write(0, 2);
        w.Write(1, 1);   // uncompressed: PCM follows verbatim

        for (int i = 0; i < sampleFrames; i++)
        {
            int baseIdx = i * channels;
            for (int ch = 0; ch < channels; ch++)
            {
                ushort s = (ushort)pcm[baseIdx + ch];
                w.Write((uint)(s >> 8), 8);   // big-endian: high byte first
                w.Write((uint)(s & 0xFF), 8);
            }
        }

        w.Write(7, 3);   // end tag
        return w.LengthBytes;
    }
}
