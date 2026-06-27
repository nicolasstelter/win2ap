using System.Diagnostics;
using System.Runtime.InteropServices;

namespace TuneBladePi.App.Services;

/// <summary>
/// Process-wide single-instance guard. The first launch owns a named mutex;
/// later launches detect it, bring the already-running window to the foreground
/// and exit — so double-launching the app just re-focuses the live copy instead
/// of spawning a second sender that would fight over the same receiver.
/// </summary>
internal static class SingleInstance
{
    // A GUID keeps the name unique to this app across all users/sessions.
    private const string MutexName = "TuneBladePi-SingleInstance-{B7E6B2F1-9C4A-4D1E-8E7C-3A2F1D0C9B84}";
    private static Mutex? _mutex;

    /// <summary>True if this process is the first instance (and now owns the mutex).</summary>
    public static bool TryAcquire()
    {
        _mutex = new Mutex(initiallyOwned: true, MutexName, out bool createdNew);
        return createdNew;
    }

    /// <summary>Bring the other running instance's main window to the foreground.</summary>
    public static void ActivateExisting()
    {
        try
        {
            var current = Process.GetCurrentProcess();
            foreach (var p in Process.GetProcessesByName(current.ProcessName))
            {
                if (p.Id == current.Id) continue;
                IntPtr handle = p.MainWindowHandle;
                if (handle == IntPtr.Zero) continue;

                if (IsIconic(handle)) ShowWindow(handle, SW_RESTORE);
                SetForegroundWindow(handle);
                break;
            }
        }
        catch
        {
            // Focusing the other window is a nicety; never block exit on it.
        }
    }

    private const int SW_RESTORE = 9;

    [DllImport("user32.dll")] private static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] private static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    [DllImport("user32.dll")] private static extern bool IsIconic(IntPtr hWnd);
}
