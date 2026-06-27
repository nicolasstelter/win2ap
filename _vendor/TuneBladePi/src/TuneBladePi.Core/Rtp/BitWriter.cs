namespace TuneBladePi.Core.Rtp;

/// <summary>
/// MSB-first bit writer over a caller-supplied byte buffer. Used to assemble the
/// (non-byte-aligned) ALAC frame bitstream. No allocation; the caller sizes the
/// buffer to the worst case.
/// </summary>
public sealed class BitWriter
{
    private readonly byte[] _buffer;
    private int _bytePos;
    private int _bitPos; // bits already filled in the current byte, from the MSB

    public BitWriter(byte[] buffer)
    {
        _buffer = buffer;
        _buffer[0] = 0;
    }

    /// <summary>Writes the low <paramref name="bits"/> bits of <paramref name="value"/> (0..32), MSB first.</summary>
    public void Write(uint value, int bits)
    {
        for (int i = bits - 1; i >= 0; i--)
        {
            if (((value >> i) & 1u) != 0)
                _buffer[_bytePos] |= (byte)(1 << (7 - _bitPos));

            if (++_bitPos == 8)
            {
                _bitPos = 0;
                if (++_bytePos < _buffer.Length)
                    _buffer[_bytePos] = 0;
            }
        }
    }

    /// <summary>Total bytes written so far (rounding the final partial byte up).</summary>
    public int LengthBytes => _bitPos == 0 ? _bytePos : _bytePos + 1;
}
