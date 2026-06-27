using NAudio.CoreAudioApi;

namespace TuneBladePi.Core.Audio;

/// <summary>
/// One selectable Windows render (playback) endpoint, as shown in the output
/// picker. <see cref="Id"/> is the stable WASAPI endpoint id persisted in
/// settings; an empty id is the sentinel for "follow the system default".
/// </summary>
public sealed record RenderDevice(string Id, string Name, bool IsDefault)
{
    /// <summary>Sentinel option meaning "always capture whatever the Windows default output is".</summary>
    public static readonly RenderDevice FollowDefault = new("", "Default output (follow Windows)", true);

    /// <summary>True for the <see cref="FollowDefault"/> sentinel (empty id).</summary>
    public bool IsFollowDefault => Id.Length == 0;
}

/// <summary>
/// Enumerates active WASAPI render endpoints for the output picker. Pure query
/// helper (no capture), kept in Core so the UI needs no direct NAudio reference.
/// </summary>
public static class AudioDevices
{
    /// <summary>
    /// Active render endpoints, with <see cref="RenderDevice.FollowDefault"/> first
    /// and the current system default flagged. Best-effort: returns at least the
    /// follow-default sentinel even if enumeration fails.
    /// </summary>
    public static IReadOnlyList<RenderDevice> ListRenderDevices()
    {
        var list = new List<RenderDevice> { RenderDevice.FollowDefault };
        try
        {
            using var en = new MMDeviceEnumerator();

            string? defaultId = null;
            try { defaultId = en.GetDefaultAudioEndpoint(DataFlow.Render, Role.Multimedia)?.ID; }
            catch { /* no default endpoint */ }

            foreach (var d in en.EnumerateAudioEndPoints(DataFlow.Render, DeviceState.Active))
            {
                using (d)
                    list.Add(new RenderDevice(d.ID, d.FriendlyName, d.ID == defaultId));
            }
        }
        catch { /* return whatever we managed to collect (at least follow-default) */ }

        return list;
    }
}
