using TuneBladePi.Core.Audio;
using Xunit;

namespace TuneBladePi.Core.Tests;

public class DriftResamplerTests
{
    [Fact]
    public void WithinDeadband_IsBitExactPassthrough()
    {
        var src = new RampSource(channels: 2);
        // buffered == target -> zero error -> ratio pinned at 1.0.
        var dr = new DriftResampler(src, () => 150.0, 150.0);

        var outBuf = new float[64];
        int n = dr.Read(outBuf, 0, 64);

        Assert.Equal(64, n);
        Assert.Equal(1.0, dr.CurrentRatio, 6);
        for (int i = 0; i < 64; i++)
            Assert.Equal((float)i, outBuf[i]);   // ramp reproduced exactly
    }

    [Fact]
    public void BufferTooFull_RaisesRatioAboveOne()
    {
        var src = new RampSource(channels: 2);
        var dr = new DriftResampler(src, () => 5000.0, 150.0);   // far above target

        dr.Read(new float[64], 0, 64);

        Assert.True(dr.CurrentRatio > 1.0, $"ratio was {dr.CurrentRatio}");
    }

    [Fact]
    public void BufferTooEmpty_LowersRatioBelowOne()
    {
        var src = new RampSource(channels: 2);
        var dr = new DriftResampler(src, () => 0.0, 10000.0);   // far below target

        dr.Read(new float[64], 0, 64);

        Assert.True(dr.CurrentRatio < 1.0, $"ratio was {dr.CurrentRatio}");
    }

    [Fact]
    public void RatioStaysWithinAuthorityLimit()
    {
        var src = new RampSource(channels: 2);
        var dr = new DriftResampler(src, () => 1_000_000.0, 0.0);

        for (int i = 0; i < 50; i++) dr.Read(new float[64], 0, 64);

        // ±0.3% authority cap from MaxDeviation.
        Assert.InRange(dr.CurrentRatio, 0.997, 1.003);
    }

    [Fact]
    public void StarvedSource_ProducesNoOutput()
    {
        var dr = new DriftResampler(new EmptySource(2), () => 150.0, 150.0);
        int n = dr.Read(new float[64], 0, 64);
        Assert.Equal(0, n);
    }
}
