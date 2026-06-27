namespace TuneBladePi.Core.Audio;

/// <summary>
/// Pure helpers for the UI VU meter (§7.3). The instantaneous L/R bar levels come
/// from <see cref="Rtp.RtpAudioSender.PeakLevels"/> (fast attack, slow release);
/// these add the slowly-falling <em>peak-hold</em> marker and a dB conversion for
/// the graduation scale. No UI dependency, so the behaviour stays unit-testable.
/// </summary>
public static class VuMeter
{
    /// <summary>
    /// Update a peak-hold value for one display tick. The marker jumps straight up to
    /// a new high, otherwise falls by <paramref name="decay"/> (a per-tick fraction of
    /// the bar, e.g. 0.03) toward zero — but never below the current
    /// <paramref name="level"/>. Inputs and the result are clamped to [0, 1].
    /// </summary>
    public static float Hold(float prevHold, float level, float decay)
    {
        level = Math.Clamp(level, 0f, 1f);
        if (level >= prevHold) return level;             // attack: snap up to the new peak
        float fallen = prevHold - Math.Max(0f, decay);   // release: ease back down…
        return Math.Clamp(Math.Max(level, fallen), 0f, 1f); // …but not under the live level
    }

    /// <summary>
    /// Convert a 0..1 linear amplitude to dBFS, floored at <paramref name="floorDb"/>
    /// (default −60). 1.0 → 0 dB, 0.5 → ≈−6 dB, ≤0 → the floor. Used to label the
    /// meter's graduation ticks.
    /// </summary>
    public static double ToDecibels(double linear, double floorDb = -60.0)
    {
        if (linear <= 0) return floorDb;
        double db = 20.0 * Math.Log10(linear);
        return db < floorDb ? floorDb : db;
    }
}
