using TuneBladePi.Core.Imaging;
using Xunit;

namespace TuneBladePi.Core.Tests;

public class AccentColorTests
{
    // Build a width*height BGRA buffer where every opaque pixel is (r,g,b).
    private static byte[] Solid(byte r, byte g, byte b, int width, int height, byte a = 255)
    {
        var buf = new byte[width * height * 4];
        for (int i = 0; i < buf.Length; i += 4)
        {
            buf[i] = b; buf[i + 1] = g; buf[i + 2] = r; buf[i + 3] = a;
        }
        return buf;
    }

    [Fact]
    public void FromBgra_VividRed_YieldsRedAccent()
    {
        var (r, g, b) = AccentColor.FromBgra(Solid(255, 0, 0, 8, 8), 8, 8, 32);
        Assert.True(r > 180, $"R={r}");
        Assert.True(g < 80 && b < 80, $"G={g} B={b}");
    }

    [Fact]
    public void FromBgra_VividBlue_YieldsBlueAccent()
    {
        var (r, g, b) = AccentColor.FromBgra(Solid(0, 0, 255, 8, 8), 8, 8, 32);
        Assert.True(b > 180, $"B={b}");
        Assert.True(r < 80 && g < 80, $"R={r} G={g}");
    }

    [Fact]
    public void FromBgra_Grayscale_FallsBackToNeutral()
    {
        var result = AccentColor.FromBgra(Solid(128, 128, 128, 8, 8), 8, 8, 32);
        Assert.Equal(AccentColor.Neutral, result);
    }

    [Fact]
    public void FromBgra_FullyTransparent_FallsBackToNeutral()
    {
        // Coloured but transparent pixels are ignored, so there is no usable hue.
        var result = AccentColor.FromBgra(Solid(255, 0, 0, 8, 8, a: 0), 8, 8, 32);
        Assert.Equal(AccentColor.Neutral, result);
    }

    [Fact]
    public void FromBgra_MuddyColor_IsLiftedToHealthySaturation()
    {
        // A desaturated teal should still come back recognisably teal (G,B over R),
        // not washed out to grey.
        var (r, g, b) = AccentColor.FromBgra(Solid(70, 110, 110, 8, 8), 8, 8, 32);
        Assert.True(g > r && b > r, $"R={r} G={g} B={b}");
    }

    [Fact]
    public void FromBgra_DegenerateInput_ReturnsNeutral()
    {
        Assert.Equal(AccentColor.Neutral, AccentColor.FromBgra([], 0, 0, 0));
        Assert.Equal(AccentColor.Neutral, AccentColor.FromBgra(new byte[16], 8, 8, 32)); // buffer too small
    }
}
