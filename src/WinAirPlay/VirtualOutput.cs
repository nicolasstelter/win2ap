using TuneBladePi.Core.Audio;

namespace WinAirPlay;

/// <summary>
/// Finds a user-installed virtual playback endpoint (typically VB-Audio CABLE Input)
/// that Windows apps can route audio to. win2ap captures that endpoint via loopback.
/// </summary>
internal static class VirtualOutput
{
    public const string InstallUrl = "https://vb-audio.com/Cable/";

    public static RenderDevice? FindVirtualCable()
    {
        foreach (var device in AudioDevices.ListRenderDevices())
        {
            if (device.IsFollowDefault)
                continue;
            if (IsVirtualCablePlayback(device.Name))
                return device;
        }

        return null;
    }

    private static bool IsVirtualCablePlayback(string name) =>
        name.Contains("CABLE Input", StringComparison.OrdinalIgnoreCase)
        || name.Contains("VB-Audio Virtual Cable", StringComparison.OrdinalIgnoreCase);
}
