namespace TuneBladePi.Core.Audio;

/// <summary>
/// A deterministic stereo sine-wave source (default 440 Hz, ~25% amplitude).
/// Lets the RTSP handshake + RTP transport be exercised end-to-end without any
/// audio actually playing on the PC — invaluable for first-light testing
/// against the Pi. Selected via <c>StreamSettings.UseTestTone</c>.
/// </summary>
public sealed class TestToneSource : IAudioSource
{
    private readonly double _frequency;
    private readonly double _amplitude;
    private long _sampleIndex;
    private volatile bool _running;

    public int SampleRate { get; }
    public int Channels => 2;

    public TestToneSource(int sampleRate = 44100, double frequency = 440.0, double amplitude = 0.25)
    {
        SampleRate = sampleRate;
        _frequency = frequency;
        _amplitude = amplitude;
    }

    public void Start() => _running = true;
    public void Stop() => _running = false;

    public int ReadPcm16(short[] buffer, int offset, int count)
    {
        if (!_running)
        {
            Array.Clear(buffer, offset, count);
            return count;
        }

        int frames = count / 2;
        double step = 2.0 * Math.PI * _frequency / SampleRate;
        for (int f = 0; f < frames; f++)
        {
            short s = (short)(Math.Sin(_sampleIndex * step) * _amplitude * 32767.0);
            buffer[offset + f * 2] = s;       // L
            buffer[offset + f * 2 + 1] = s;   // R
            _sampleIndex++;
        }
        return count;
    }

    public void Dispose() => Stop();
}
