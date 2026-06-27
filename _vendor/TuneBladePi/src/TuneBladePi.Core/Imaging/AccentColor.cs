namespace TuneBladePi.Core.Imaging;

/// <summary>
/// Derives a tasteful UI accent colour from cover-art pixels (§7.2) — the same idea
/// as the Pi's now-playing screen, so the app's accent tracks the album. Pure maths
/// over a BGRA buffer (no WPF/WinRT types), so it is unit-testable; the WPF side just
/// downscales the artwork and hands over the pixels.
/// </summary>
public static class AccentColor
{
    /// <summary>Neutral fallback when the art is (near-)grayscale or unreadable.</summary>
    public static readonly (byte R, byte G, byte B) Neutral = (120, 120, 120);

    /// <summary>
    /// Pick an accent from a 32-bit BGRA pixel buffer. Pixels are averaged weighted by
    /// saturation (and de-emphasised when very dark/very light) so a single vivid hue
    /// wins over muddy background tones; the result is normalised in HSL to a mid
    /// lightness / healthy saturation that reads well as an accent. A near-grayscale
    /// image yields <see cref="Neutral"/>.
    /// </summary>
    public static (byte R, byte G, byte B) FromBgra(ReadOnlySpan<byte> bgra, int width, int height, int stride)
    {
        if (width <= 0 || height <= 0 || stride < width * 4 || bgra.Length < stride * height)
            return Neutral;

        double wr = 0, wg = 0, wb = 0, wsum = 0;   // saturation-weighted accumulation
        for (int y = 0; y < height; y++)
        {
            int row = y * stride;
            for (int x = 0; x < width; x++)
            {
                int i = row + x * 4;
                byte b = bgra[i], g = bgra[i + 1], r = bgra[i + 2], a = bgra[i + 3];
                if (a < 16) continue;   // ignore (near-)transparent pixels

                var (_, s, l) = RgbToHsl(r, g, b);
                double weight = s * (1.0 - Math.Abs(l - 0.5) * 1.2);
                if (weight <= 0) continue;

                wr += r * weight; wg += g * weight; wb += b * weight; wsum += weight;
            }
        }

        if (wsum < 1e-4) return Neutral;   // essentially colourless

        var (h, sat, _) = RgbToHsl(
            (byte)Math.Round(wr / wsum), (byte)Math.Round(wg / wsum), (byte)Math.Round(wb / wsum));

        sat = Math.Clamp(Math.Max(sat, 0.45) * 1.1, 0, 0.95);   // lift muddy colours
        return HslToRgb(h, sat, 0.55);                          // fixed mid lightness
    }

    private static (double H, double S, double L) RgbToHsl(byte r, byte g, byte b)
    {
        double rf = r / 255.0, gf = g / 255.0, bf = b / 255.0;
        double max = Math.Max(rf, Math.Max(gf, bf));
        double min = Math.Min(rf, Math.Min(gf, bf));
        double l = (max + min) / 2.0;
        double d = max - min;
        if (d < 1e-6) return (0, 0, l);

        double s = l > 0.5 ? d / (2.0 - max - min) : d / (max + min);
        double h;
        if (max == rf) h = (gf - bf) / d + (gf < bf ? 6 : 0);
        else if (max == gf) h = (bf - rf) / d + 2;
        else h = (rf - gf) / d + 4;
        return (h / 6.0, s, l);
    }

    private static (byte R, byte G, byte B) HslToRgb(double h, double s, double l)
    {
        if (s <= 1e-6)
        {
            byte v = (byte)Math.Round(l * 255);
            return (v, v, v);
        }
        double q = l < 0.5 ? l * (1 + s) : l + s - l * s;
        double p = 2 * l - q;
        double r = HueToChannel(p, q, h + 1.0 / 3);
        double g = HueToChannel(p, q, h);
        double b = HueToChannel(p, q, h - 1.0 / 3);
        return ((byte)Math.Round(r * 255), (byte)Math.Round(g * 255), (byte)Math.Round(b * 255));
    }

    private static double HueToChannel(double p, double q, double t)
    {
        if (t < 0) t += 1;
        if (t > 1) t -= 1;
        if (t < 1.0 / 6) return p + (q - p) * 6 * t;
        if (t < 1.0 / 2) return q;
        if (t < 2.0 / 3) return p + (q - p) * (2.0 / 3 - t) * 6;
        return p;
    }
}
