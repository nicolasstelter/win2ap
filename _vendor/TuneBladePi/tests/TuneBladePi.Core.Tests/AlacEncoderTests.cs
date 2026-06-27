using TuneBladePi.Core.Rtp;
using Xunit;

namespace TuneBladePi.Core.Tests;

public class AlacEncoderTests
{
    [Theory]
    [InlineData(352, 2)]
    [InlineData(1, 1)]
    [InlineData(64, 2)]
    public void MaxFrameSize_MatchesFormula(int frames, int channels)
    {
        int expected = (frames * channels * 16 + 32) / 8 + 8;
        Assert.Equal(expected, AlacEncoder.MaxFrameSize(frames, channels));
    }

    [Fact]
    public void Encode_OneStereoFrame_HasExpectedBitLayout()
    {
        // Two distinct samples so byte order is unambiguous.
        short[] pcm = { 0x1234, 0x5678 };
        var output = new byte[AlacEncoder.MaxFrameSize(1, 2)];

        int n = AlacEncoder.Encode(pcm, 1, 2, output);

        // header(23) + 2*16 PCM + 3 end = 58 bits -> 8 bytes.
        Assert.Equal(8, n);

        var r = new BitReader(output);
        Assert.Equal(1u, r.Read(3));   // element tag
        Assert.Equal(0u, r.Read(4));
        Assert.Equal(0u, r.Read(8));
        Assert.Equal(0u, r.Read(4));
        Assert.Equal(0u, r.Read(1));   // not 32-bit length
        Assert.Equal(0u, r.Read(2));
        Assert.Equal(1u, r.Read(1));   // "uncompressed" flag
        Assert.Equal(0x1234u, r.Read(16));  // L, big-endian
        Assert.Equal(0x5678u, r.Read(16));  // R, big-endian
        Assert.Equal(7u, r.Read(3));   // end tag
    }

    [Fact]
    public void Encode_NegativeSample_IsWrittenAsUnsignedBigEndian()
    {
        short[] pcm = { -1, -32768 };   // 0xFFFF, 0x8000
        var output = new byte[AlacEncoder.MaxFrameSize(1, 2)];

        AlacEncoder.Encode(pcm, 1, 2, output);

        var r = new BitReader(output);
        r.Read(23);                     // skip header
        Assert.Equal(0xFFFFu, r.Read(16));
        Assert.Equal(0x8000u, r.Read(16));
        Assert.Equal(7u, r.Read(3));
    }

    [Fact]
    public void Encode_MultipleFrames_RoundTripsAllSamples()
    {
        short[] pcm = { 100, -100, 200, -200, 300, -300 };  // 3 stereo frames
        var output = new byte[AlacEncoder.MaxFrameSize(3, 2)];

        AlacEncoder.Encode(pcm, 3, 2, output);

        var r = new BitReader(output);
        r.Read(23);
        foreach (short s in pcm)
            Assert.Equal((uint)(ushort)s, r.Read(16));
        Assert.Equal(7u, r.Read(3));
    }
}
