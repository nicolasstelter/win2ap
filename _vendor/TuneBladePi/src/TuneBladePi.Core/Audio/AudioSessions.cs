using System.Diagnostics;
using NAudio.CoreAudioApi;

namespace TuneBladePi.Core.Audio;

/// <summary>
/// One selectable audio source for the capture picker: either the whole Windows
/// mix (the <see cref="WholeSystem"/> sentinel) or a single application, identified
/// by its process id. Mirrors <see cref="RenderDevice"/> for the output picker.
/// </summary>
/// <remarks>
/// Per-application capture relies on the Windows <em>process loopback</em> API, which
/// only exists on Windows 10 build 20348 (21H2 server) / Windows 11 and later — see
/// <see cref="AudioSessions.IsPerAppCaptureSupported"/>. Enumerating the running
/// sessions works everywhere; only the capture itself is gated.
/// </remarks>
public sealed record AudioSession(uint ProcessId, string DisplayName)
{
    /// <summary>Sentinel option meaning "capture the whole Windows mix" (the default).</summary>
    public static readonly AudioSession WholeSystem = new(0, "All applications (whole system)");

    /// <summary>True for the <see cref="WholeSystem"/> sentinel (process id 0).</summary>
    public bool IsWholeSystem => ProcessId == 0;
}

/// <summary>
/// Enumerates the applications currently playing audio (the Windows volume-mixer
/// list), for the capture-source picker. Pure query helper (no capture), kept in
/// Core so the UI needs no direct NAudio reference.
/// </summary>
public static class AudioSessions
{
    /// <summary>
    /// True when this OS supports per-application loopback capture (Windows 10 build
    /// 20348 / Windows 11 or newer). .NET reports the real build via RtlGetVersion,
    /// so this is reliable regardless of the app's compatibility manifest.
    /// </summary>
    public static bool IsPerAppCaptureSupported =>
        OperatingSystem.IsWindowsVersionAtLeast(10, 0, 20348);

    /// <summary>
    /// The applications currently rendering audio, with <see cref="AudioSession.WholeSystem"/>
    /// first. Sessions are merged across every active output device and de-duplicated
    /// by process id; the Windows "system sounds" pseudo-session and dead processes are
    /// skipped. Best-effort: returns at least the whole-system sentinel if enumeration
    /// fails.
    /// </summary>
    public static IReadOnlyList<AudioSession> ListAudioSessions()
    {
        var list = new List<AudioSession> { AudioSession.WholeSystem };
        var seen = new HashSet<uint>();

        try
        {
            using var en = new MMDeviceEnumerator();
            foreach (var device in en.EnumerateAudioEndPoints(DataFlow.Render, DeviceState.Active))
            {
                using (device)
                {
                    SessionCollection sessions;
                    try { sessions = device.AudioSessionManager.Sessions; }
                    catch { continue; }   // device may not expose a session manager
                    if (sessions is null) continue;

                    for (int i = 0; i < sessions.Count; i++)
                    {
                        AudioSessionControl s;
                        try { s = sessions[i]; } catch { continue; }

                        uint pid;
                        try
                        {
                            if (s.IsSystemSoundsSession) continue;
                            pid = s.GetProcessID;
                        }
                        catch { continue; }

                        if (pid == 0 || !seen.Add(pid)) continue;

                        string name = ResolveName(s, pid);
                        if (!string.IsNullOrWhiteSpace(name))
                            list.Add(new AudioSession(pid, name));
                    }
                }
            }
        }
        catch { /* return whatever we managed to collect (at least the sentinel) */ }

        // Stable, friendly order: sentinel stays first, apps alphabetical.
        return list
            .Take(1)
            .Concat(list.Skip(1).OrderBy(a => a.DisplayName, StringComparer.CurrentCultureIgnoreCase))
            .ToList();
    }

    /// <summary>
    /// Pick the friendliest label for a session: a real session display name, else the
    /// process's main-window title, else its executable name, else a bare "PID n".
    /// </summary>
    private static string ResolveName(AudioSessionControl session, uint pid)
    {
        string? display = null;
        try { display = session.DisplayName; } catch { /* ignore */ }

        // Session display names are often empty or a "@file,-123" resource reference; skip those.
        if (!string.IsNullOrWhiteSpace(display) && !display.StartsWith('@'))
            return display.Trim();

        try
        {
            using var p = Process.GetProcessById((int)pid);
            if (!string.IsNullOrWhiteSpace(p.MainWindowTitle))
                return p.MainWindowTitle.Trim();
            if (!string.IsNullOrWhiteSpace(p.ProcessName))
                return p.ProcessName;
        }
        catch { /* process gone or access denied */ }

        return $"PID {pid}";
    }
}
