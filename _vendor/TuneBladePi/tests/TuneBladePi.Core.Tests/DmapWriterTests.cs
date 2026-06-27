using System.Buffers.Binary;
using System.Text;
using TuneBladePi.Core.Rtsp;
using Xunit;

namespace TuneBladePi.Core.Tests;

public class DmapWriterTests
{
    private static string Tag(byte[] b, int off) => Encoding.ASCII.GetString(b, off, 4);
    private static uint Len(byte[] b, int off) => BinaryPrimitives.ReadUInt32BigEndian(b.AsSpan(off, 4));

    [Fact]
    public void BuildMetadata_WrapsAtomsInMlitContainer()
    {
        byte[] b = DmapWriter.BuildMetadata("Hi", "", "");

        // outer "mlit" header + inner "minm" atom (8 header + 2 payload = 10)
        Assert.Equal("mlit", Tag(b, 0));
        Assert.Equal(10u, Len(b, 4));
        Assert.Equal("minm", Tag(b, 8));
        Assert.Equal(2u, Len(b, 12));
        Assert.Equal("Hi", Encoding.UTF8.GetString(b, 16, 2));
        Assert.Equal(18, b.Length);
    }

    [Fact]
    public void BuildMetadata_EmptyFieldsAreOmitted()
    {
        byte[] b = DmapWriter.BuildMetadata("T", "", "ALB");

        Assert.Equal("mlit", Tag(b, 0));
        // inner = minm(8+1) + asal(8+3) = 20 ; no asar atom
        Assert.Equal(20u, Len(b, 4));
        Assert.Equal("minm", Tag(b, 8));
        Assert.Equal(1u, Len(b, 12));
        Assert.Equal("T", Encoding.UTF8.GetString(b, 16, 1));
        Assert.Equal("asal", Tag(b, 17));
        Assert.Equal(3u, Len(b, 21));
        Assert.Equal("ALB", Encoding.UTF8.GetString(b, 25, 3));
    }

    [Fact]
    public void BuildMetadata_OrderIsTitleArtistAlbum()
    {
        byte[] b = DmapWriter.BuildMetadata("ti", "ar", "al");

        Assert.Equal("minm", Tag(b, 8));
        Assert.Equal("asar", Tag(b, 8 + 8 + 2));
        Assert.Equal("asal", Tag(b, 8 + (8 + 2) + (8 + 2)));
    }

    [Fact]
    public void BuildMetadata_Utf8LengthCountsBytesNotChars()
    {
        // "é" is two UTF-8 bytes.
        byte[] b = DmapWriter.BuildMetadata("é", "", "");
        Assert.Equal(2u, Len(b, 12));
    }
}
