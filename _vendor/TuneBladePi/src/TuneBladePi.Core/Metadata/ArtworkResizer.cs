using Windows.Graphics.Imaging;
using Windows.Storage.Streams;

namespace TuneBladePi.Core.Metadata;

/// <summary>
/// Downscales and re-compresses cover art before it is pushed to the receiver.
/// The Pi's display is small, so shipping a multi-megabyte thumbnail just wastes
/// latency and Wi-Fi bandwidth. Uses the Windows imaging APIs (the same WinRT
/// family already used to read the thumbnail), so Core needs no GDI+ / ImageSharp
/// dependency. Always best-effort: on any failure the original bytes are returned.
/// </summary>
public static class ArtworkResizer
{
    /// <summary>
    /// Return a JPEG no larger than <paramref name="maxEdge"/> px on its longest
    /// side, at roughly <paramref name="quality"/> (0–100). A source that is already
    /// a small-enough JPEG is returned untouched; if re-encoding ends up larger than
    /// the original, the smaller of the two is returned.
    /// </summary>
    public static async Task<byte[]> ShrinkAsync(byte[] source, int maxEdge, int quality = 85)
    {
        if (source is null || source.Length == 0 || maxEdge <= 0) return source ?? [];

        try
        {
            using var inStream = new InMemoryRandomAccessStream();
            using (var writer = new DataWriter(inStream))
            {
                writer.WriteBytes(source);
                await writer.StoreAsync();
                writer.DetachStream();   // keep inStream alive past the writer's dispose
            }
            inStream.Seek(0);

            var decoder = await BitmapDecoder.CreateAsync(inStream);
            uint w = decoder.PixelWidth, h = decoder.PixelHeight;
            uint maxDim = Math.Max(w, h);
            if (maxDim == 0) return source;

            bool alreadyJpeg = decoder.DecoderInformation.CodecId == BitmapDecoder.JpegDecoderId;
            if (maxDim <= (uint)maxEdge && alreadyJpeg) return source;   // already within budget

            double scale = maxDim > (uint)maxEdge ? (double)maxEdge / maxDim : 1.0;
            uint tw = Math.Max(1, (uint)Math.Round(w * scale));
            uint th = Math.Max(1, (uint)Math.Round(h * scale));

            var transform = new BitmapTransform
            {
                ScaledWidth = tw,
                ScaledHeight = th,
                InterpolationMode = BitmapInterpolationMode.Fant,
            };

            var pixelData = await decoder.GetPixelDataAsync(
                BitmapPixelFormat.Bgra8, BitmapAlphaMode.Ignore, transform,
                ExifOrientationMode.RespectExifOrientation, ColorManagementMode.DoNotColorManage);

            using var outStream = new InMemoryRandomAccessStream();
            var options = new BitmapPropertySet
            {
                { "ImageQuality", new BitmapTypedValue((float)(quality / 100.0), Windows.Foundation.PropertyType.Single) },
            };
            var encoder = await BitmapEncoder.CreateAsync(BitmapEncoder.JpegEncoderId, outStream, options);
            encoder.SetPixelData(BitmapPixelFormat.Bgra8, BitmapAlphaMode.Ignore, tw, th, 96, 96, pixelData.DetachPixelData());
            await encoder.FlushAsync();

            var outBytes = new byte[(int)outStream.Size];
            using (var reader = new DataReader(outStream.GetInputStreamAt(0)))
            {
                await reader.LoadAsync((uint)outStream.Size);
                reader.ReadBytes(outBytes);
            }

            return outBytes.Length > 0 && outBytes.Length < source.Length ? outBytes : source;
        }
        catch
        {
            return source;   // never break a metadata push over a bad image
        }
    }
}
