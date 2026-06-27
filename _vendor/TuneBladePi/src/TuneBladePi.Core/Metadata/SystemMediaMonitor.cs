using TuneBladePi.Core.Common;
using Windows.Media.Control;
using Windows.Storage.Streams;

namespace TuneBladePi.Core.Metadata;

/// <summary>
/// Watches the Windows "now playing" system media session (the same data the
/// volume-flyout media controls show) via GSMTC, and raises <see cref="Changed"/>
/// whenever the current track or playback state changes. This is the source of
/// the metadata we forward to the Pi.
///
/// Everything is best-effort: if no app exposes a media session, the monitor
/// simply reports <see cref="TrackMetadata.Empty"/>.
/// </summary>
public sealed class SystemMediaMonitor : IAsyncDisposable
{
    private GlobalSystemMediaTransportControlsSessionManager? _manager;
    private GlobalSystemMediaTransportControlsSession? _session;
    private volatile bool _disposed;

    // GSMTC fires MediaProperties + PlaybackInfo + Timeline events almost together
    // on a track change. Debounce that burst into a single refresh, and coalesce
    // overlapping refreshes so we never read the same thumbnail twice in a row.
    private readonly System.Threading.Timer _debounce;
    private readonly SemaphoreSlim _refreshGate = new(1, 1);
    private volatile bool _refreshRequested;
    private const int DebounceMs = 200;

    public event Action<TrackMetadata>? Changed;
    public event Action<string>? Log;

    public TrackMetadata Current { get; private set; } = TrackMetadata.Empty;

    public SystemMediaMonitor()
    {
        _debounce = new System.Threading.Timer(
            _ => RefreshAsync().SafeFireAndForget(ex => Log?.Invoke($"Media refresh failed: {ex.Message}")),
            null, Timeout.Infinite, Timeout.Infinite);
    }

    public async Task StartAsync()
    {
        try
        {
            _manager = await GlobalSystemMediaTransportControlsSessionManager.RequestAsync();
            _manager.CurrentSessionChanged += OnCurrentSessionChanged;
            HookSession(_manager.GetCurrentSession());
            await RefreshAsync();
        }
        catch (Exception ex)
        {
            Log?.Invoke($"Media monitor unavailable: {ex.Message}");
        }
    }

    private void OnCurrentSessionChanged(GlobalSystemMediaTransportControlsSessionManager sender, CurrentSessionChangedEventArgs args)
    {
        HookSession(sender.GetCurrentSession());
        ScheduleRefresh();
    }

    private void HookSession(GlobalSystemMediaTransportControlsSession? session)
    {
        if (_session is not null)
        {
            try
            {
                _session.MediaPropertiesChanged -= OnMediaPropsChanged;
                _session.PlaybackInfoChanged -= OnPlaybackChanged;
                _session.TimelinePropertiesChanged -= OnTimelineChanged;
            }
            catch { /* session going away */ }
        }
        _session = session;
        if (_session is not null)
        {
            _session.MediaPropertiesChanged += OnMediaPropsChanged;
            _session.PlaybackInfoChanged += OnPlaybackChanged;
            _session.TimelinePropertiesChanged += OnTimelineChanged;
        }
    }

    private void OnMediaPropsChanged(GlobalSystemMediaTransportControlsSession s, MediaPropertiesChangedEventArgs e) => ScheduleRefresh();
    private void OnPlaybackChanged(GlobalSystemMediaTransportControlsSession s, PlaybackInfoChangedEventArgs e) => ScheduleRefresh();
    private void OnTimelineChanged(GlobalSystemMediaTransportControlsSession s, TimelinePropertiesChangedEventArgs e) => ScheduleRefresh();

    /// <summary>(Re)arm the debounce timer; the actual refresh runs once the burst settles.</summary>
    private void ScheduleRefresh()
    {
        if (_disposed) return;
        try { _debounce.Change(DebounceMs, Timeout.Infinite); }
        catch (ObjectDisposedException) { /* shutting down */ }
    }

    /// <summary>
    /// Re-reads the current session and raises <see cref="Changed"/>. Coalesced:
    /// overlapping calls collapse into one in-flight refresh, which re-runs once more
    /// if another request arrived while it was working (so the latest state always wins).
    /// </summary>
    public async Task RefreshAsync()
    {
        if (_disposed) return;
        _refreshRequested = true;
        if (!await _refreshGate.WaitAsync(0).ConfigureAwait(false)) return;   // a refresh is already running
        try
        {
            while (_refreshRequested && !_disposed)
            {
                _refreshRequested = false;
                await RefreshCoreAsync().ConfigureAwait(false);
            }
        }
        finally { _refreshGate.Release(); }
    }

    private async Task RefreshCoreAsync()
    {
        var session = _session;
        if (session is null)
        {
            Update(TrackMetadata.Empty);
            return;
        }

        try
        {
            var props = await session.TryGetMediaPropertiesAsync();
            var playback = session.GetPlaybackInfo();
            var timeline = session.GetTimelineProperties();

            byte[]? art = null;
            if (props?.Thumbnail is not null)
                art = await ReadThumbnailAsync(props.Thumbnail);

            bool playing = playback?.PlaybackStatus
                == GlobalSystemMediaTransportControlsSessionPlaybackStatus.Playing;

            TimeSpan? duration = timeline?.EndTime > TimeSpan.Zero ? timeline.EndTime : null;
            TimeSpan? position = timeline?.Position;

            Update(new TrackMetadata
            {
                Title = props?.Title ?? "",
                Artist = props?.Artist ?? "",
                Album = props?.AlbumTitle ?? "",
                Artwork = art,
                Duration = duration,
                Position = position,
                IsPlaying = playing,
                SourceApp = session.SourceAppUserModelId ?? "",
            });
        }
        catch (Exception ex)
        {
            Log?.Invoke($"Media refresh failed: {ex.Message}");
        }
    }

    private static async Task<byte[]?> ReadThumbnailAsync(IRandomAccessStreamReference thumbRef)
    {
        try
        {
            using var stream = await thumbRef.OpenReadAsync();
            uint size = (uint)stream.Size;
            if (size == 0 || size > 4_000_000) return null;   // sanity cap
            var buffer = new Windows.Storage.Streams.Buffer(size);
            await stream.ReadAsync(buffer, size, InputStreamOptions.None);
            var bytes = new byte[buffer.Length];
            using var reader = DataReader.FromBuffer(buffer);
            reader.ReadBytes(bytes);
            return bytes;
        }
        catch { return null; }
    }

    private void Update(TrackMetadata next)
    {
        Current = next;
        if (!_disposed) Changed?.Invoke(next);
    }

    public async ValueTask DisposeAsync()
    {
        _disposed = true;
        await _debounce.DisposeAsync().ConfigureAwait(false);
        HookSession(null);
        if (_manager is not null)
            _manager.CurrentSessionChanged -= OnCurrentSessionChanged;
    }
}
