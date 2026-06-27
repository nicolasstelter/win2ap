using TuneBladePi.Core.Audio;
using Xunit;

namespace TuneBladePi.Core.Tests;

public class VuMeterTests
{
    [Fact]
    public void Hold_SnapsUpToNewPeak_Immediately()
    {
        // A louder level overrides the previous hold straight away (fast attack).
        Assert.Equal(0.8f, VuMeter.Hold(0.2f, 0.8f, 0.03f), 5);
    }

    [Fact]
    public void Hold_DecaysByDecayAmount_WhenLevelDrops()
    {
        // Below the held peak, the marker falls by exactly `decay` toward zero.
        Assert.Equal(0.57f, VuMeter.Hold(0.6f, 0.1f, 0.03f), 5);
    }

    [Fact]
    public void Hold_NeverFallsBelowLiveLevel()
    {
        // The hold tracks the live level when that is higher than the decayed value.
        Assert.Equal(0.5f, VuMeter.Hold(0.51f, 0.5f, 0.30f), 5);
    }

    [Fact]
    public void Hold_ClampsIntoUnitRange()
    {
        Assert.Equal(1f, VuMeter.Hold(0.9f, 5f, 0.03f), 5);    // level clamped to 1
        Assert.Equal(0f, VuMeter.Hold(0.02f, 0f, 0.03f), 5);   // can't go below 0
    }

    [Theory]
    [InlineData(1.0, 0.0)]
    [InlineData(0.5, -6.0206)]
    [InlineData(0.1, -20.0)]
    public void ToDecibels_MapsLinearToDb(double linear, double expectedDb)
    {
        Assert.Equal(expectedDb, VuMeter.ToDecibels(linear), 3);
    }

    [Fact]
    public void ToDecibels_FloorsSilenceAtFloor()
    {
        Assert.Equal(-60.0, VuMeter.ToDecibels(0.0), 5);
        Assert.Equal(-72.0, VuMeter.ToDecibels(0.0, -72.0), 5);
    }
}
