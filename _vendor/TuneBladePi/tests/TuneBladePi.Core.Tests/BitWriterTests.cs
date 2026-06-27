using TuneBladePi.Core.Rtp;
using Xunit;

namespace TuneBladePi.Core.Tests;

public class BitWriterTests
{
    [Fact]
    public void Write_PacksBitsMsbFirstWithinAByte()
    {
        var buf = new byte[4];
        var w = new BitWriter(buf);
        w.Write(0b101, 3);
        w.Write(0b11111, 5);

        Assert.Equal(1, w.LengthBytes);
        Assert.Equal(0b10111111, buf[0]);
    }

    [Fact]
    public void Write_SpanningByteBoundary_RoundsLengthUp()
    {
        var w = new BitWriter(new byte[4]);
        w.Write(0xFF, 8);
        w.Write(1, 1);

        Assert.Equal(2, w.LengthBytes);   // 9 bits -> 2 bytes
    }

    [Fact]
    public void Write_RoundTripsThroughBitReader()
    {
        var buf = new byte[8];
        var w = new BitWriter(buf);
        w.Write(0x2A, 6);     // 101010
        w.Write(0x3, 2);      // 11
        w.Write(0x1234, 16);

        var r = new BitReader(buf);
        Assert.Equal(0x2Au, r.Read(6));
        Assert.Equal(0x3u, r.Read(2));
        Assert.Equal(0x1234u, r.Read(16));
    }
}
