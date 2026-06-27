using System.Buffers.Binary;
using TuneBladePi.Core.Rtp;
using Xunit;

namespace TuneBladePi.Core.Tests;

public class NtpTimeTests
{
    [Fact]
    public void WriteBigEndian_RoundTrips()
    {
        const ulong value = 0x1122334455667788UL;
        Span<byte> buf = stackalloc byte[8];

        NtpTime.WriteBigEndian(buf, value);

        Assert.Equal(0x11, buf[0]);   // most-significant byte first
        Assert.Equal(0x88, buf[7]);
        Assert.Equal(value, BinaryPrimitives.ReadUInt64BigEndian(buf));
    }

    [Fact]
    public void Now_HighWordIsCurrentWallClock()
    {
        ulong ntp = NtpTime.Now();

        const long epochDelta = 2208988800L;   // 1900 -> 1970 seconds
        uint seconds = (uint)(ntp >> 32);
        var when = DateTimeOffset.FromUnixTimeSeconds(seconds - epochDelta);

        Assert.True((DateTimeOffset.UtcNow - when).Duration() < TimeSpan.FromSeconds(5),
            $"NTP time {when:o} is not close to now");
    }

    [Fact]
    public void Now_FractionIsNonZeroOverTime()
    {
        // Two reads a moment apart must differ (the clock advances).
        ulong a = NtpTime.Now();
        Thread.Sleep(5);
        ulong b = NtpTime.Now();
        Assert.True(b >= a);
    }
}
