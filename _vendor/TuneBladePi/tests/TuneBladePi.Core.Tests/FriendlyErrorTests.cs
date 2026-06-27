using System.Net.Sockets;
using TuneBladePi.Core.AirPlay;
using Xunit;

namespace TuneBladePi.Core.Tests;

public class FriendlyErrorTests
{
    [Fact]
    public void Describe_ConnectionRefused_MentionsRefusal()
    {
        var ex = new SocketException((int)SocketError.ConnectionRefused);
        string msg = FriendlyError.Describe(ex, "192.168.129.12", 5000);
        Assert.Contains("refusée", msg);
        Assert.Contains("192.168.129.12", msg);
    }

    [Fact]
    public void Describe_HostNotFoundSocket_MentionsHost()
    {
        var ex = new SocketException((int)SocketError.HostNotFound);
        string msg = FriendlyError.Describe(ex, "nope.local", 5000);
        Assert.Contains("introuvable", msg);
    }

    [Fact]
    public void Describe_Timeout_MentionsDelay()
    {
        string msg = FriendlyError.Describe(new TimeoutException(), "host", 5000);
        Assert.Contains("dépassé", msg);
    }

    [Fact]
    public void Describe_WrappedSocketException_IsUnwrapped()
    {
        var inner = new SocketException((int)SocketError.NetworkUnreachable);
        var ex = new InvalidOperationException("connect failed", inner);
        string msg = FriendlyError.Describe(ex, "host", 5000);
        Assert.Contains("injoignable", msg);
    }

    [Fact]
    public void Describe_Rtsp453_ReportsBusy()
    {
        var ex = new InvalidOperationException("ANNOUNCE failed: 453 Not Enough Bandwidth");
        string msg = FriendlyError.Describe(ex, "host", 5000);
        Assert.Contains("occupé", msg);
    }

    [Fact]
    public void Describe_OtherRtspCode_ReportsRefusal()
    {
        var ex = new InvalidOperationException("ANNOUNCE failed: 500 Internal");
        string msg = FriendlyError.Describe(ex, "host", 5000);
        Assert.Contains("500", msg);
    }

    [Fact]
    public void Describe_UnknownException_FallsBackToMessage()
    {
        var ex = new Exception("something unusual happened");
        string msg = FriendlyError.Describe(ex, "host", 5000);
        Assert.Equal("something unusual happened", msg);
    }
}
