namespace TuneBladePi.Core.Metadata;

/// <summary>
/// A snapshot of "what is currently playing" on the Windows side, sourced from
/// the system media session (GSMTC). Pushed to the receiver as RAOP metadata so
/// shairport-sync — and the Pi's now-playing display — can show it, with no
/// changes required on the Pi.
/// </summary>
public sealed record TrackMetadata
{
    public string Title { get; init; } = "";
    public string Artist { get; init; } = "";
    public string Album { get; init; } = "";

    /// <summary>JPEG/PNG cover-art bytes, or null when unavailable.</summary>
    public byte[]? Artwork { get; init; }

    public TimeSpan? Duration { get; init; }
    public TimeSpan? Position { get; init; }
    public bool IsPlaying { get; init; }

    /// <summary>The source app (e.g. "Spotify", "chrome"), informational only.</summary>
    public string SourceApp { get; init; } = "";

    public bool HasText => Title.Length > 0 || Artist.Length > 0 || Album.Length > 0;

    /// <summary>True when title/artist/album differ (ignores art/position).</summary>
    public bool SameTextAs(TrackMetadata? other) =>
        other is not null && other.Title == Title && other.Artist == Artist && other.Album == Album;

    public static readonly TrackMetadata Empty = new();
}
