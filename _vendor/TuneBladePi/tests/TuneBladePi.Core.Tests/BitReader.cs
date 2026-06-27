namespace TuneBladePi.Core.Tests;

/// <summary>
/// Minimal MSB-first bit reader used by the encoder tests to decode the ALAC /
/// BitWriter bitstreams the same way a receiver would, so assertions describe the
/// wire format rather than shifted raw bytes.
/// </summary>
internal sealed class BitReader
{
    private readonly byte[] _b;
    private int _bytePos;
    private int _bitPos;

    public BitReader(byte[] buffer) => _b = buffer;

    public uint Read(int bits)
    {
        uint v = 0;
        for (int i = 0; i < bits; i++)
        {
            v <<= 1;
            v |= (uint)((_b[_bytePos] >> (7 - _bitPos)) & 1);
            if (++_bitPos == 8) { _bitPos = 0; _bytePos++; }
        }
        return v;
    }
}
