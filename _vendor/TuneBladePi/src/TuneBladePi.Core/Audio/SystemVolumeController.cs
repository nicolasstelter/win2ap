using NAudio.CoreAudioApi;

namespace TuneBladePi.Core.Audio;

/// <summary>
/// Mutes the default Windows render endpoint while streaming so the program isn't
/// heard twice — once from the PC speakers and once (slightly delayed) from the Pi.
///
/// This is safe for the capture path: WASAPI loopback taps the audio-engine mix
/// <em>before</em> the endpoint mute is applied (the same reason OBS keeps recording
/// desktop audio when you mute the tray volume), so the Pi still receives audio.
/// The previous mute state is remembered and restored on <see cref="Restore"/>.
/// </summary>
public sealed class SystemVolumeController : IDisposable
{
    private readonly object _gate = new();
    private MMDevice? _device;
    private bool _previousMute;
    private bool _applied;

    /// <summary>Mute the default render endpoint, remembering its prior state.</summary>
    public bool MuteDefaultRender()
    {
        lock (_gate)
        {
            if (_applied) return true;
            try
            {
                var enumerator = new MMDeviceEnumerator();
                _device = enumerator.GetDefaultAudioEndpoint(DataFlow.Render, Role.Multimedia);
                _previousMute = _device.AudioEndpointVolume.Mute;
                if (!_previousMute) _device.AudioEndpointVolume.Mute = true;
                _applied = true;
                return true;
            }
            catch
            {
                _device?.Dispose();
                _device = null;
                return false;
            }
        }
    }

    /// <summary>Restore the endpoint to the mute state it had before streaming.</summary>
    public void Restore()
    {
        lock (_gate)
        {
            if (_applied && _device is not null)
            {
                try { _device.AudioEndpointVolume.Mute = _previousMute; } catch { /* device gone */ }
            }
            _applied = false;
            _device?.Dispose();
            _device = null;
        }
    }

    public void Dispose() => Restore();
}
