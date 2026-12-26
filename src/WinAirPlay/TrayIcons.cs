namespace WinAirPlay;

internal static class TrayIcons
{
    private static Icon? _idle;
    private static Icon? _streaming;

    public static Icon Idle => _idle ??= LoadTrayIcon("tray.ico") ?? SystemIcons.Application;

    public static Icon Streaming => _streaming ??= LoadTrayIcon("tray-streaming.ico") ?? Idle;

    private static Icon? LoadTrayIcon(string fileName)
    {
        var fromResource = LoadEmbedded($"WinAirPlay.Assets.{fileName}");
        if (fromResource is not null)
            return fromResource;

        var fromDisk = Path.Combine(AppContext.BaseDirectory, "Assets", fileName);
        if (File.Exists(fromDisk))
        {
            try
            {
                return new Icon(fromDisk);
            }
            catch
            {
                // fall through
            }
        }

        return null;
    }

    private static Icon? LoadEmbedded(string resourceName)
    {
        var stream = typeof(TrayIcons).Assembly.GetManifestResourceStream(resourceName);
        if (stream is null)
            return null;
        using (stream)
            return new Icon(stream);
    }
}