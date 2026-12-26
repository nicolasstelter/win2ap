using Microsoft.Win32;

namespace WinAirPlay;

/// <summary>
/// Registers win2ap in the per-user "run at sign-in" list via
/// HKCU\Software\Microsoft\Windows\CurrentVersion\Run. No admin required.
/// </summary>
internal static class StartupRegistration
{
    private const string RunKeyPath = @"Software\Microsoft\Windows\CurrentVersion\Run";
    private const string ValueName = "win2ap";

    public static bool IsEnabled()
    {
        var registered = TryGetRegisteredPath();
        var current = Environment.ProcessPath;
        if (string.IsNullOrEmpty(registered) || string.IsNullOrEmpty(current))
            return false;
        return PathsMatch(registered, current);
    }

    public static bool Set(bool enabled)
    {
        try
        {
            using var key = Registry.CurrentUser.CreateSubKey(RunKeyPath, writable: true);
            if (key is null)
                return false;

            if (enabled)
            {
                var exe = Environment.ProcessPath;
                if (string.IsNullOrEmpty(exe))
                    return false;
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

    private static string? TryGetRegisteredPath()
    {
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(RunKeyPath, writable: false);
            return key?.GetValue(ValueName) as string;
        }
        catch
        {
            return null;
        }
    }

    internal static bool PathsMatch(string registeredValue, string currentPath)
    {
        var registered = NormalizePath(Unquote(registeredValue.Trim()));
        var current = NormalizePath(currentPath);
        return registered.Length > 0
            && current.Length > 0
            && string.Equals(registered, current, StringComparison.OrdinalIgnoreCase);
    }

    private static string Unquote(string value)
    {
        if (value.Length >= 2 && value[0] == '"' && value[^1] == '"')
            return value[1..^1];
        return value;
    }

    private static string NormalizePath(string path) =>
        Path.GetFullPath(path).TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);
}