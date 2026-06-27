using TuneBladePi.Core.Audio;
using Xunit;

namespace TuneBladePi.Core.Tests;

public class DownmixTests
{
    private const float Minus3dB = 0.7071068f;

    [Fact]
    public void BuildDownmix_Stereo_IsIdentity()
    {
        var (l, r) = StereoFromMultiChannel.BuildDownmix(2);
        Assert.Equal(new[] { 1f, 0f }, l);
        Assert.Equal(new[] { 0f, 1f }, r);
    }

    [Fact]
    public void BuildDownmix_Mono_GoesToLeftOnly()
    {
        var (l, r) = StereoFromMultiChannel.BuildDownmix(1);
        Assert.Equal(new[] { 1f }, l);
        Assert.Equal(new[] { 0f }, r);
    }

    [Fact]
    public void BuildDownmix_FiveOne_FoldsCenterAndSurround_DropsLfe()
    {
        var (l, r) = StereoFromMultiChannel.BuildDownmix(6);

        // FL, FR
        Assert.Equal(1f, l[0]);
        Assert.Equal(1f, r[1]);
        // FC -> both at -3 dB
        Assert.Equal(Minus3dB, l[2], 5);
        Assert.Equal(Minus3dB, r[2], 5);
        // LFE (index 3) dropped
        Assert.Equal(0f, l[3]);
        Assert.Equal(0f, r[3]);
        // BL -> left, BR -> right
        Assert.Equal(Minus3dB, l[4], 5);
        Assert.Equal(Minus3dB, r[5], 5);
    }

    [Fact]
    public void Read_FoldsMultichannelFrameToStereo()
    {
        // 5.1 frame (in-range so nothing clamps): FL, FR, FC, LFE, BL, BR.
        var src = new ConstantFrameSource(new[] { 0.1f, 0.2f, 0.3f, 0.9f, 0.05f, 0.06f });
        var mix = new StereoFromMultiChannel(src);

        var outBuf = new float[2];
        int n = mix.Read(outBuf, 0, 2);

        Assert.Equal(2, n);
        // LFE (0.9) must NOT leak into the mix; FC + rear fold in at -3 dB.
        float expectedL = 0.1f + 0.3f * Minus3dB + 0.05f * Minus3dB;
        float expectedR = 0.2f + 0.3f * Minus3dB + 0.06f * Minus3dB;
        Assert.Equal(expectedL, outBuf[0], 4);
        Assert.Equal(expectedR, outBuf[1], 4);
    }

    [Fact]
    public void Read_ClampsToUnitRange()
    {
        var src = new ConstantFrameSource(new[] { 5f, -5f });   // stereo, out of range
        var mix = new StereoFromMultiChannel(src);

        var outBuf = new float[2];
        mix.Read(outBuf, 0, 2);

        Assert.Equal(1f, outBuf[0]);
        Assert.Equal(-1f, outBuf[1]);
    }
}
