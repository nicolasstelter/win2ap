using System.Buffers.Binary;
using System.Text;

namespace TuneBladePi.Core.Rtsp;

/// <summary>
/// Builds the DMAP ("application/x-dmap-tagged") payload that RAOP senders push
/// via SET_PARAMETER to carry track metadata. Each atom is
///   4-byte ASCII tag + 4-byte big-endian length + UTF-8 payload.
/// shairport-sync skips the first 8 bytes (an outer container header) and then
/// iterates the inner atoms, forwarding each as a "core/&lt;tag&gt;" metadata item —
/// e.g. minm → title, asar → artist, asal → album.
/// </summary>
public static class DmapWriter
{
    /// <summary>
    /// Encodes title/artist/album into a DMAP listing item ("mlit") container.
    /// Empty fields are omitted.
    /// </summary>
    public static byte[] BuildMetadata(string title, string artist, string album)
    {
        using var inner = new MemoryStream();
        WriteAtom(inner, "minm", title);    // item name  → title
        WriteAtom(inner, "asar", artist);   // artist
        WriteAtom(inner, "asal", album);    // album

        byte[] innerBytes = inner.ToArray();

        using var outer = new MemoryStream();
        WriteTagHeader(outer, "mlit", innerBytes.Length);  // outer container (skipped by receiver)
        outer.Write(innerBytes, 0, innerBytes.Length);
        return outer.ToArray();
    }

    private static void WriteAtom(Stream s, string tag, string value)
    {
        if (string.IsNullOrEmpty(value)) return;
        byte[] payload = Encoding.UTF8.GetBytes(value);
        WriteTagHeader(s, tag, payload.Length);
        s.Write(payload, 0, payload.Length);
    }

    private static void WriteTagHeader(Stream s, string tag, int length)
    {
        Span<byte> hdr = stackalloc byte[8];
        Encoding.ASCII.GetBytes(tag, hdr[..4]);
        BinaryPrimitives.WriteUInt32BigEndian(hdr[4..], (uint)length);
        s.Write(hdr);
    }
}
