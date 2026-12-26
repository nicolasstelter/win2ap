using System.Runtime.InteropServices;

namespace WinAirPlay;

/// <summary>
/// WinExe tray builds have no console; CLI subcommands attach to the parent shell or allocate one.
/// </summary>
internal static class NativeConsole
{
    private const int AttachParentProcess = -1;

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool AttachConsole(int dwProcessId);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool AllocConsole();

    public static void EnsureForCli()
    {
        if (AttachConsole(AttachParentProcess))
            return;

        if (!AllocConsole())
            return;

        try
        {
            var stdout = Console.OpenStandardOutput();
            var writer = new StreamWriter(stdout) { AutoFlush = true };
            Console.SetOut(writer);
            Console.SetError(writer);
        }
        catch
        {
            // Best effort — CLI may still work when launched from a terminal.
        }
    }
}