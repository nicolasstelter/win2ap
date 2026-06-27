using System.IO;
using TuneBladePi.Core.Configuration;
using Xunit;

namespace TuneBladePi.Core.Tests;

public class SettingsStoreTests
{
    private static string TempPath() =>
        Path.Combine(Path.GetTempPath(), "tbp-tests", Guid.NewGuid().ToString("N"), "settings.json");

    [Fact]
    public void SaveThenLoad_RoundTripsValues()
    {
        string path = TempPath();
        try
        {
            var s = new StreamSettings
            {
                ReceiverHost = "10.0.0.5",
                RtspPort = 7000,
                VolumeDb = -12.5,
                Theme = "Light",
                AutoReconnect = false,
                RenderDeviceId = "{device-id}",
                CaptureProcessId = 4242u,
                MuteLocalDuringStream = false,
            };

            SettingsStore.Save(s, path);
            var loaded = SettingsStore.Load(path);

            Assert.Equal("10.0.0.5", loaded.ReceiverHost);
            Assert.Equal(7000, loaded.RtspPort);
            Assert.Equal(-12.5, loaded.VolumeDb);
            Assert.Equal("Light", loaded.Theme);
            Assert.False(loaded.AutoReconnect);
            Assert.Equal("{device-id}", loaded.RenderDeviceId);
            Assert.Equal(4242u, loaded.CaptureProcessId);
            Assert.False(loaded.MuteLocalDuringStream);
        }
        finally { Cleanup(path); }
    }

    [Fact]
    public void Load_CorruptFile_FallsBackToDefaults()
    {
        string path = TempPath();
        try
        {
            Directory.CreateDirectory(Path.GetDirectoryName(path)!);
            File.WriteAllText(path, "{ this is not valid json ");

            var loaded = SettingsStore.Load(path);

            Assert.Equal(new StreamSettings().ReceiverHost, loaded.ReceiverHost);
            Assert.Equal(5000, loaded.RtspPort);
        }
        finally { Cleanup(path); }
    }

    [Fact]
    public void Load_MissingFile_ReturnsDefaults()
    {
        var loaded = SettingsStore.Load(TempPath());
        Assert.Equal(44100, loaded.SampleRate);
        Assert.True(loaded.AutoReconnect);
    }

    [Fact]
    public void Save_CreatesMissingDirectory()
    {
        string path = TempPath();
        try
        {
            SettingsStore.Save(new StreamSettings(), path);
            Assert.True(File.Exists(path));
        }
        finally { Cleanup(path); }
    }

    private static void Cleanup(string path)
    {
        try
        {
            var dir = Path.GetDirectoryName(path);
            if (dir is not null && Directory.Exists(dir)) Directory.Delete(dir, true);
        }
        catch { /* best-effort */ }
    }
}
