namespace TuneBladePi.Core.Audio;

/// <summary>
/// A pull-based source of interleaved 16-bit-signed stereo PCM at a fixed sample
/// rate. Pull (rather than push) lets the RTP sender pace itself exactly to the
/// RAOP packet cadence (352 samples each), avoiding double-buffering/drift.
///
/// Implementations always behave like an "infinite" stream: when the underlying
/// device has nothing to give (e.g. nothing is playing on the PC), <see
/// cref="ReadPcm16"/> fills the remainder with silence and still returns the
/// full requested count, so the receiver's clock never starves.
/// </summary>
public interface IAudioSource : IDisposable
{
    int SampleRate { get; }
    int Channels { get; }

    void Start();
    void Stop();

    /// <summary>
    /// Fills <paramref name="buffer"/>[offset .. offset+count) with interleaved
    /// S16 samples (count = sampleFrames * Channels). Always returns
    /// <paramref name="count"/>; short reads are padded with silence.
    /// </summary>
    int ReadPcm16(short[] buffer, int offset, int count);
}
