using NAudio.Wave;

namespace TuneBladePi.Core.Tests;

/// <summary>An ISampleProvider emitting an incrementing ramp (0,1,2,…) so tests
/// can assert exact sample-for-sample passthrough.</summary>
internal sealed class RampSource : ISampleProvider
{
    private float _next;
    public WaveFormat WaveFormat { get; }

    public RampSource(int channels = 2, int rate = 44100)
        => WaveFormat = WaveFormat.CreateIeeeFloatWaveFormat(rate, channels);

    public int Read(float[] buffer, int offset, int count)
    {
        for (int i = 0; i < count; i++) buffer[offset + i] = _next++;
        return count;
    }
}

/// <summary>An ISampleProvider that hands out a fixed interleaved frame on a loop,
/// used to feed the downmix with a known multichannel sample.</summary>
internal sealed class ConstantFrameSource : ISampleProvider
{
    private readonly float[] _frame;
    public WaveFormat WaveFormat { get; }

    public ConstantFrameSource(float[] frame, int rate = 44100)
    {
        _frame = frame;
        WaveFormat = WaveFormat.CreateIeeeFloatWaveFormat(rate, frame.Length);
    }

    public int Read(float[] buffer, int offset, int count)
    {
        for (int i = 0; i < count; i++) buffer[offset + i] = _frame[i % _frame.Length];
        return count;
    }
}

/// <summary>An always-starved source (returns 0), to test downstream starvation.</summary>
internal sealed class EmptySource : ISampleProvider
{
    public WaveFormat WaveFormat { get; }
    public EmptySource(int channels = 2, int rate = 44100)
        => WaveFormat = WaveFormat.CreateIeeeFloatWaveFormat(rate, channels);
    public int Read(float[] buffer, int offset, int count) => 0;
}
