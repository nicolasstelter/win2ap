using TuneBladePi.Core.Rtsp;
using Xunit;

namespace TuneBladePi.Core.Tests;

public class RtspResponseTests
{
    private const string Head =
        "RTSP/1.0 200 OK\r\n" +
        "CSeq: 1\r\n" +
        "Session: 12345\r\n" +
        "Transport: RTP/AVP/UDP;unicast;mode=record;server_port=6000;control_port=6001\r\n";

    [Fact]
    public void Parse_ReadsStatusLine()
    {
        var r = RtspResponse.Parse(Head, "body");
        Assert.Equal(200, r.StatusCode);
        Assert.Equal("OK", r.StatusText);
        Assert.True(r.IsSuccess);
        Assert.Equal("body", r.Body);
    }

    [Fact]
    public void Parse_HeaderLookupIsCaseInsensitive()
    {
        var r = RtspResponse.Parse(Head);
        Assert.Equal("1", r.Header("cseq"));
        Assert.Equal("12345", r.Header("SESSION"));
        Assert.Null(r.Header("absent"));
    }

    [Fact]
    public void TransportField_ExtractsNumericFields()
    {
        var r = RtspResponse.Parse(Head);
        Assert.Equal(6000, r.TransportField("server_port"));
        Assert.Equal(6001, r.TransportField("control_port"));
        Assert.Null(r.TransportField("timing_port"));
    }

    [Fact]
    public void Parse_StatusTextPreservesSpaces()
    {
        var r = RtspResponse.Parse("RTSP/1.0 453 Not Enough Bandwidth\r\n");
        Assert.Equal(453, r.StatusCode);
        Assert.Equal("Not Enough Bandwidth", r.StatusText);
        Assert.False(r.IsSuccess);
    }

    [Fact]
    public void Parse_ErrorStatus_IsNotSuccess()
    {
        var r = RtspResponse.Parse("RTSP/1.0 404 Not Found\r\n");
        Assert.False(r.IsSuccess);
        Assert.Equal(404, r.StatusCode);
    }
}
