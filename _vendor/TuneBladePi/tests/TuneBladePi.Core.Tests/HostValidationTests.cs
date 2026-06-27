using TuneBladePi.Core.Common;
using Xunit;

namespace TuneBladePi.Core.Tests;

public class HostValidationTests
{
    [Theory]
    [InlineData("192.168.129.12")]
    [InlineData("10.0.0.1")]
    [InlineData("::1")]
    [InlineData("fe80::1")]
    [InlineData("raspberrypi.local")]
    [InlineData("hifi")]
    [InlineData("example.com")]
    [InlineData(" 192.168.1.1 ")]   // trimmed
    public void IsValidHostOrIp_AcceptsIpsAndHostNames(string host)
        => Assert.True(HostValidation.IsValidHostOrIp(host));

    [Theory]
    [InlineData(null)]
    [InlineData("")]
    [InlineData("   ")]
    [InlineData("hello world")]     // space is illegal in a host name
    [InlineData("a/b")]
    public void IsValidHostOrIp_RejectsEmptyOrMalformed(string? host)
        => Assert.False(HostValidation.IsValidHostOrIp(host));
}
