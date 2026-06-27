using TuneBladePi.Core.Rtp;
using Xunit;

namespace TuneBladePi.Core.Tests;

public class AudioPeaksTests
{
    [Fact]
    public void Stereo_Attack_JumpsToPerChannelPeak()
    {
        var (l, r) = RtpAudioSender.ComputePeaks(new short[] { 32767, 16384 }, 2, 2, 0f, 0f);
        Assert.Equal(32767f / 32768f, l, 4);
        Assert.Equal(16384f / 32768f, r, 4);
    }

    [Fact]
    public void Release_DecaysTowardQuieterTarget()
    {
        // prev = 1.0, block is silent -> new = 1.0 + (0 - 1.0)*0.20 = 0.8
        var (l, r) = RtpAudioSender.ComputePeaks(new short[] { 0, 0 }, 2, 2, 1.0f, 1.0f);
        Assert.Equal(0.8f, l, 4);
        Assert.Equal(0.8f, r, 4);
    }

    [Fact]
    public void Mono_MirrorsLeftIntoRight()
    {
        var (l, r) = RtpAudioSender.ComputePeaks(new short[] { 16384 }, 1, 1, 0f, 0f);
        Assert.Equal(0.5f, l, 3);
        Assert.Equal(l, r);
    }

    [Fact]
    public void UsesAbsoluteValue()
    {
        var (l, _) = RtpAudioSender.ComputePeaks(new short[] { -32768, 0 }, 2, 2, 0f, 0f);
        Assert.Equal(1.0f, l, 4);   // |−32768| / 32768 = 1.0
    }

    [Fact]
    public void Attack_OverridesLowerPreviousValue()
    {
        // Louder than prev (0.1) -> takes target instantly.
        var (l, _) = RtpAudioSender.ComputePeaks(new short[] { 32768 / 2, 0 }, 2, 2, 0.1f, 0.1f);
        Assert.Equal(0.5f, l, 3);
    }

    [Fact]
    public void OnlyScansRequestedCount()
    {
        // count = 2 means only the first stereo frame is examined; the loud
        // second frame must be ignored.
        var pcm = new short[] { 100, 100, 32767, 32767 };
        var (l, _) = RtpAudioSender.ComputePeaks(pcm, 2, 2, 0f, 0f);
        Assert.Equal(100f / 32768f, l, 4);
    }
}
