using Microsoft.Win32;

namespace TuneBladePi.App.Services;

/// <summary>
/// Registers (or removes) TuneBladePi in the per-user "run at sign-in" list via
/// <c>HKCU\Software\Microsoft\Windows\CurrentVersion\Run</c>. This needs no admin
/// rights, applies immediately, and is removed cleanly when the option is turned
/// off. Every call is best-effort and never throws.
/// </summary>
internal static class StartupRegistration
{
    private const string RunKeyPath = @"Software\Microsoft\Windows\CurrentVersion\Run";
    private const string ValueName = "TuneBladePi";

    /// <summary>
    /// The executable Windows should launch at sign-in, quoted to survive spaces.
    /// For a WPF app this is the apphost .exe even under a single-file publish.
    /// </summary>
    private static string? ExecutablePath => Environment.ProcessPath;

    /// <summary>True if the Run value is present (the app is set to launch at sign-in).</summary>
    public static bool IsEnabled()
    {
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(RunKeyPath, writable: false);
            return key?.GetValue(ValueName) is string s && !string.IsNullOrWhiteSpace(s);
        }
        catch
        {
            return false;
        }
    }

    /// <summary>
    /// Add or remove the Run value to match <paramref name="enabled"/>.
    /// Returns false if the registry could not be written (e.g. locked-down policy).
    /// </summary>
    public static bool Set(bool enabled)
    {
        try
        {
            using var key = Registry.CurrentUser.CreateSubKey(RunKeyPath, writable: true);
            if (key is null) return false;

            if (enabled)
            {
                string? exe = ExecutablePath;
                if (string.IsNullOrEmpty(exe)) return false;
                key.SetValue(ValueName, $"\"{exe}\"", RegistryValueKind.String);
            }
            else
            {
                key.DeleteValue(ValueName, throwOnMissingValue: false);
            }

            return true;
        }
        catch
        {
            return false;
        }
    }
}
