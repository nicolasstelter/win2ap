namespace WinAirPlay;

/// <summary>
/// Ensures only one tray instance per user session (sign-in launch vs manual start).
/// </summary>
internal static class SingleInstance
{
    private const string MutexName = "win2ap-SingleInstance-{A3F2C8E1-4B9D-4F6A-9E2C-1D0B7A5E8F44}";
    private static Mutex? _mutex;

    public static bool TryAcquire()
    {
        _mutex = new Mutex(initiallyOwned: true, MutexName, out bool createdNew);
        return createdNew;
    }
}