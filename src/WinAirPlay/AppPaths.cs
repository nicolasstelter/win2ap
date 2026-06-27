namespace WinAirPlay;

internal static class AppPaths
{
    public static string LogFile =>
        Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
            "WinAirPlay",
            "stream.log");

    public static string ResolveNodeExe()
    {
        var overridePath = Environment.GetEnvironmentVariable("WIN_AIRPLAY_NODE");
        if (!string.IsNullOrWhiteSpace(overridePath) && File.Exists(overridePath))
            return overridePath;

        var pathNode = Environment.GetEnvironmentVariable("PATH")?
            .Split(';', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries)
            .Select(dir => Path.Combine(dir, "node.exe"))
            .FirstOrDefault(File.Exists);
        if (pathNode is not null)
            return pathNode;

        var programFiles = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles);
        var defaultNode = Path.Combine(programFiles, "nodejs", "node.exe");
        return File.Exists(defaultNode) ? defaultNode : "node";
    }

    public static bool TryResolveStreamPaths(out string repoRoot, out string nodeScript, out string captureExe)
    {
        var exeDir = AppContext.BaseDirectory.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);

        captureExe = Path.Combine(exeDir, "win-airplay-capture.exe");

        var scriptCandidates = new[]
        {
            Path.Combine(exeDir, "scripts", "airplay-send.js"),
            Path.GetFullPath(Path.Combine(exeDir, "..", "scripts", "airplay-send.js")),
        };
        nodeScript = scriptCandidates.FirstOrDefault(File.Exists) ?? scriptCandidates[0];

        repoRoot = exeDir;
        for (var i = 0; i < 8; i++)
        {
            if (Directory.Exists(Path.Combine(repoRoot, "node_modules", "@lox-audioserver", "node-airplay-sender")))
                break;
            var parent = Path.GetFullPath(Path.Combine(repoRoot, ".."));
            if (parent == repoRoot) break;
            repoRoot = parent;
        }

        var hasNodeModules = Directory.Exists(Path.Combine(repoRoot, "node_modules", "@lox-audioserver", "node-airplay-sender"));
        return File.Exists(nodeScript) && File.Exists(captureExe) && hasNodeModules;
    }

    public static string SettingsFile =>
        Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
            "WinAirPlay",
            "settings.json");

    public static string PairingsDir =>
        Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
            "WinAirPlay",
            "pairings");

    public static string FirewallScript
    {
        get
        {
            var script = Path.Combine(AppContext.BaseDirectory, "scripts", "setup-firewall.ps1");
            if (File.Exists(script))
                return script;
            return Path.GetFullPath(Path.Combine(AppContext.BaseDirectory, "..", "..", "..", "..", "scripts", "setup-firewall.ps1"));
        }
    }
}
