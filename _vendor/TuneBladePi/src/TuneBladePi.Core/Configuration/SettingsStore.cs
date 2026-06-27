using System.IO;
using System.Text.Json;

namespace TuneBladePi.Core.Configuration;

/// <summary>
/// Loads and saves <see cref="StreamSettings"/> as JSON under
/// %APPDATA%\TuneBladePi\settings.json. Pure I/O, no UI dependency, so it can be
/// unit-tested and reused from any front-end.
/// </summary>
public static class SettingsStore
{
    private static readonly JsonSerializerOptions JsonOptions = new() { WriteIndented = true };

    public static string DefaultPath { get; } = Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData),
        "TuneBladePi", "settings.json");

    public static StreamSettings Load(string? path = null)
    {
        path ??= DefaultPath;
        try
        {
            if (File.Exists(path))
            {
                var json = File.ReadAllText(path);
                var loaded = JsonSerializer.Deserialize<StreamSettings>(json);
                if (loaded is not null)
                    return loaded;
            }
        }
        catch
        {
            // Corrupt/unreadable file -> fall back to defaults rather than crash.
        }
        return new StreamSettings();
    }

    public static void Save(StreamSettings settings, string? path = null)
    {
        path ??= DefaultPath;
        var dir = Path.GetDirectoryName(path);
        if (!string.IsNullOrEmpty(dir))
            Directory.CreateDirectory(dir);
        File.WriteAllText(path, JsonSerializer.Serialize(settings, JsonOptions));
    }
}
