using System.Windows.Media;
using System.Windows.Media.Imaging;
using TuneBladePi.Core.Imaging;

namespace TuneBladePi.App.Services;

/// <summary>
/// Bridges WPF artwork to the pure <see cref="AccentColor"/> extractor (§7.2):
/// downscales the cover to a small thumbnail, reads its BGRA pixels and asks Core for
/// a representative accent. Tiny sample size keeps it cheap; runs only when metadata
/// (and thus the cover) changes.
/// </summary>
public static class AccentColorExtractor
{
    private const int Sample = 24;   // thumbnail edge sampled for the dominant hue

    /// <summary>Derive an accent <see cref="Color"/> from <paramref name="source"/>, or null if unusable.</summary>
    public static Color? FromImage(ImageSource? source)
    {
        if (source is not BitmapSource bmp || bmp.PixelWidth <= 0 || bmp.PixelHeight <= 0)
            return null;

        try
        {
            double scale = (double)Sample / Math.Max(bmp.PixelWidth, bmp.PixelHeight);
            BitmapSource small = scale < 1.0
                ? new TransformedBitmap(bmp, new ScaleTransform(scale, scale))
                : bmp;
            var bgra = new FormatConvertedBitmap(small, PixelFormats.Bgra32, null, 0);

            int w = bgra.PixelWidth, h = bgra.PixelHeight, stride = w * 4;
            var pixels = new byte[stride * h];
            bgra.CopyPixels(pixels, stride, 0);

            var (r, g, b) = AccentColor.FromBgra(pixels, w, h, stride);
            return Color.FromRgb(r, g, b);
        }
        catch
        {
            return null;   // odd codec / locked bitmap — just skip the dynamic accent
        }
    }
}
