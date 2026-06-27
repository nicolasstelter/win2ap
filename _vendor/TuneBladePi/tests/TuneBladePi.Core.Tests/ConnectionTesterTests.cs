using System.Net;
using System.Net.Sockets;
using TuneBladePi.Core.AirPlay;
using Xunit;

namespace TuneBladePi.Core.Tests;

public class ConnectionTesterTests
{
    [Fact]
    public async Task TestAsync_EmptyHost_Fails()
    {
        var res = await ConnectionTester.TestAsync("", 5000);
        Assert.False(res.Ok);
        Assert.Contains("Aucune adresse", res.Message);
    }

    [Theory]
    [InlineData(0)]
    [InlineData(70000)]
    [InlineData(-1)]
    public async Task TestAsync_InvalidPort_Fails(int port)
    {
        var res = await ConnectionTester.TestAsync("127.0.0.1", port);
        Assert.False(res.Ok);
        Assert.Contains("Port invalide", res.Message);
    }

    [Fact]
    public async Task TestAsync_OpenPort_Succeeds()
    {
        var listener = new TcpListener(IPAddress.Loopback, 0);
        listener.Start();
        int port = ((IPEndPoint)listener.LocalEndpoint).Port;
        try
        {
            var res = await ConnectionTester.TestAsync("127.0.0.1", port, 5);
            Assert.True(res.Ok, res.Message);
            Assert.Contains("OK", res.Message);
        }
        finally { listener.Stop(); }
    }
}
