using System.Buffers.Binary;

namespace TuneBladePi.Core.Rtp;

/// <summary>
/// 64-bit NTP timestamps (seconds since 1900-01-01 in the high 32 bits, binary
/// fraction in the low 32) as used by the RAOP timing and sync protocols.
/// </summary>
public static class NtpTime
{
    // Seconds between the NTP epoch (1900) and the Unix epoch (1970).
    private const long EpochDeltaSeconds = 2208988800L;

    /// <summary>Current wall-clock time as a 64-bit NTP timestamp.</summary>
    public static ulong Now()
    {
        var now = DateTimeOffset.UtcNow;
        double unixSeconds = now.ToUnixTimeMilliseconds() / 1000.0;
        double ntpSeconds = unixSeconds + EpochDeltaSeconds;

        uint seconds = (uint)ntpSeconds;
        uint fraction = (uint)((ntpSeconds - seconds) * 4294967296.0); // * 2^32
        return ((ulong)seconds << 32) | fraction;
    }

    /// <summary>Writes an NTP timestamp big-endian into <paramref name="dest"/> at <paramref name="offset"/>.</summary>
    public static void WriteBigEndian(Span<byte> dest, ulong ntp)
        => BinaryPrimitives.WriteUInt64BigEndian(dest, ntp);
}
