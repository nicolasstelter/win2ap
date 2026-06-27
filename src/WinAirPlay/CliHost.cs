using TuneBladePi.Core.AirPlay;
using TuneBladePi.Core.Configuration;
using TuneBladePi.Core.Discovery;

namespace WinAirPlay;

internal static class CliHost
{
    public static async Task<int> RunAsync(string[] args, CancellationToken ct = default)
    {
        if (args.Length == 0)
            return Usage();

        using var cts = CancellationTokenSource.CreateLinkedTokenSource(ct);
        Console.CancelKeyPress += (_, e) =>
        {
            e.Cancel = true;
            cts.Cancel();
        };

        try
        {
            var cmd = args[0].ToLowerInvariant();
            return cmd switch
            {
                "discover" or "scan" => await DiscoverAsync(),
                "test" => await TestFromArgs(args, cts.Token),
                "stream" => await StreamFromArgs(args.Skip(1).ToArray(), cts.Token),
                "stream-legacy" => await StreamLegacyAsync(ParseStreamSettings(args.Skip(1).ToArray()), cts.Token),
                "firewall" => Firewall(args.ElementAtOrDefault(1)),
                "tray" => RunTray(),
                "help" or "-h" or "--help" => Usage(),
                _ => Unknown(cmd),
            };
        }
        catch (Exception ex)
        {
            Console.Error.WriteLine($"Error: {ex.Message}");
            return 1;
        }
    }

    private static int RunTray()
    {
        ApplicationConfiguration.Initialize();
        Application.Run(new TrayApplicationContext());
        return 0;
    }

    private static int Unknown(string cmd)
    {
        Console.WriteLine($"Unknown command: {cmd}");
        return Usage();
    }

    private static int Usage()
    {
        Console.WriteLine("""
WinAirPlay — stream Windows system audio to AirPlay receivers (Apple TV, HomePod, …)

Usage:
  win-airplay                     Open system tray (default)
  win-airplay tray                Open system tray
  win-airplay discover            Scan the LAN for AirPlay audio receivers
  win-airplay test <host> [--port N]   Test RTSP handshake (no audio)
  win-airplay stream <host> [--port N] [--pin CODE] [--name LABEL]
  win-airplay stream --pick         Discover, pick a receiver, then stream
  win-airplay stream-legacy <host>  RAOP-only path (shairport-sync, no pairing)
  win-airplay firewall <host>       Add inbound UDP firewall rule for receiver

Notes:
  • PC and receiver must be on the same Wi‑Fi/LAN.
  • If handshake succeeds but you hear nothing, run the firewall command (admin).
  • Press Ctrl+C to stop streaming.

Audio stack powered by TuneBladePi.Core (https://github.com/guinic/TuneBladePi)
""");
        return 1;
    }

    private static async Task<int> DiscoverAsync()
    {
        Console.WriteLine("Scanning for AirPlay receivers (_raop._tcp)…");
        var receivers = await RaopDiscovery.DiscoverAsync(TimeSpan.FromSeconds(4));
        if (receivers.Count == 0)
        {
            Console.WriteLine("No receivers found. Check Wi‑Fi and that AirPlay is enabled on the device.");
            return 1;
        }

        Console.WriteLine($"Found {receivers.Count} receiver(s):");
        foreach (var r in receivers)
            Console.WriteLine($"  [{r.Host}:{r.Port}] {r.Name}  (txt: {r.Txt.Count} records)");
        return 0;
    }

    private static async Task<int> TestFromArgs(string[] args, CancellationToken ct)
    {
        if (args.Length < 2)
            return Usage();
        var port = 5000;
        if (args.Length >= 4 && args[2] == "--port")
            port = int.Parse(args[3]);
        else if (args.Length >= 3 && int.TryParse(args[2], out var p))
            port = p;
        return await TestAsync(args[1], port);
    }

    private static async Task<int> TestAsync(string host, int port)
    {
        Console.WriteLine($"Testing connection to {host}:{port}…");
        var result = await ConnectionTester.TestAsync(host, port);
        Console.WriteLine(result.Ok ? $"OK — {result.Message}" : $"FAIL — {result.Message}");
        return result.Ok ? 0 : 1;
    }

    private static async Task<int> StreamFromArgs(string[] args, CancellationToken ct)
    {
        if (args.Length >= 1 && args[0].Equals("--pick", StringComparison.OrdinalIgnoreCase))
            return await PickAndStreamAsync(args.Skip(1).ToArray(), ct);

        string? host = null;
        var port = 7000;
        string? pin = null;
        var name = "WinAirPlay";

        for (var i = 0; i < args.Length; i++)
        {
            var a = args[i];
            if (a == "--port" && i + 1 < args.Length) port = int.Parse(args[++i]);
            else if (a == "--pin" && i + 1 < args.Length) pin = args[++i];
            else if (a == "--name" && i + 1 < args.Length) name = args[++i];
            else if (!a.StartsWith('-')) host = a;
        }

        if (host is null)
            return Usage();

        await using var session = new AirPlayStreamSession();
        session.LogLine += Console.WriteLine;
        session.NeedPin += receiverName =>
        {
            Console.WriteLine();
            Console.Write($"Enter the 4-digit code shown on “{receiverName}”: ");
            var entered = Console.ReadLine()?.Trim();
            if (!string.IsNullOrEmpty(entered))
                session.SubmitPinAsync(entered).GetAwaiter().GetResult();
        };

        Console.WriteLine($"Streaming to {host}:{port} (AirPlay 2 + pairing).");
        Console.WriteLine("If you hear nothing on the TV, run: win-airplay firewall " + host);

        try
        {
            await session.StartAsync(host, port, pin, name, muteLocal: false, renderDeviceId: null, ct);
            await Task.Delay(Timeout.Infinite, ct);
        }
        catch (OperationCanceledException)
        {
            Console.WriteLine("Stopping…");
        }

        return 0;
    }

    private static async Task<int> PickAndStreamAsync(string[] streamArgs, CancellationToken ct)
    {
        var receivers = await RaopDiscovery.DiscoverAsync(TimeSpan.FromSeconds(4), ct);
        if (receivers.Count == 0)
        {
            Console.WriteLine("No receivers found.");
            return 1;
        }

        Console.WriteLine("Pick a receiver:");
        for (var i = 0; i < receivers.Count; i++)
            Console.WriteLine($"  {i + 1}. {receivers[i].Display}");

        Console.Write("Enter number: ");
        var input = Console.ReadLine();
        if (!int.TryParse(input, out var pick) || pick < 1 || pick > receivers.Count)
        {
            Console.WriteLine("Invalid choice.");
            return 1;
        }

        var chosen = receivers[pick - 1];
        var args = new List<string> { chosen.Host, "--port", chosen.Port.ToString(), "--name", chosen.Name };
        args.AddRange(streamArgs);
        return await StreamFromArgs(args.ToArray(), ct);
    }

    private static async Task<int> StreamLegacyAsync(StreamSettings settings, CancellationToken ct)
    {
        using var session = new AirPlaySession(settings);
        var connected = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);

        session.Log += line => Console.WriteLine($"[{DateTime.Now:HH:mm:ss}] {line}");
        session.StateChanged += (_, e) =>
        {
            Console.WriteLine($"[{DateTime.Now:HH:mm:ss}] {e.State}: {e.Message}");
            if (e.State is AirPlayState.Streaming)
                connected.TrySetResult(true);
            if (e.State is AirPlayState.Error)
                connected.TrySetResult(false);
        };
        session.FirewallLikelyBlocking += () =>
            Console.WriteLine("WARNING: Receiver may not reach this PC (firewall). Run: win-airplay firewall <host>");

        Console.WriteLine($"Connecting to {settings.ReceiverHost}:{settings.RtspPort}…");
        await session.ConnectAsync(ct);

        using var reg = ct.Register(() =>
        {
            try { session.DisconnectAsync().GetAwaiter().GetResult(); }
            catch { /* best effort */ }
        });

        var reached = await Task.WhenAny(connected.Task, Task.Delay(12_000, ct)) == connected.Task
                      && connected.Task.Result;
        if (!reached)
        {
            Console.WriteLine("Failed to start streaming (timeout or error).");
            await session.DisconnectAsync();
            return 1;
        }

        Console.WriteLine("Streaming system audio. Press Ctrl+C to stop.");
        try
        {
            await Task.Delay(Timeout.Infinite, ct);
        }
        catch (OperationCanceledException)
        {
            Console.WriteLine("Stopping…");
        }

        await session.DisconnectAsync();
        Console.WriteLine("Disconnected.");
        return 0;
    }

    private static StreamSettings ParseStreamSettings(string[] args)
    {
        var settings = new StreamSettings
        {
            SenderName = "WinAirPlay",
            UseTestTone = false,
            MuteLocalDuringStream = false,
            SendMetadata = true,
            AutoReconnect = true,
            VolumeDb = -18.0,
            LatencySamples = 88200,
        };

        var i = 0;
        if (args.Length > 0 && !args[0].StartsWith('-'))
        {
            settings.ReceiverHost = args[0];
            i = 1;
        }

        while (i < args.Length)
        {
            var flag = args[i];
            switch (flag)
            {
                case "--port" when i + 1 < args.Length:
                    settings.RtspPort = int.Parse(args[++i]);
                    break;
                case "--latency-ms" when i + 1 < args.Length:
                    var ms = int.Parse(args[++i]);
                    settings.LatencySamples = (int)(ms * settings.SampleRate / 1000.0);
                    break;
                case "--volume-db" when i + 1 < args.Length:
                    settings.VolumeDb = double.Parse(args[++i]);
                    break;
                case "--mute-local":
                    settings.MuteLocalDuringStream = true;
                    break;
                case "--no-metadata":
                    settings.SendMetadata = false;
                    break;
                case "--name" when i + 1 < args.Length:
                    settings.SenderName = args[++i];
                    break;
                default:
                    throw new ArgumentException($"Unknown or incomplete option: {flag}");
            }
            i++;
        }

        if (string.IsNullOrWhiteSpace(settings.ReceiverHost))
            throw new ArgumentException("Receiver host is required.");

        return settings;
    }

    private static int Firewall(string? host)
    {
        if (string.IsNullOrWhiteSpace(host))
            return Usage();

        try
        {
            AirPlayStreamSession.RequestFirewallRule(host);
            Console.WriteLine("Firewall setup launched (UAC). Approve the prompt if shown.");
            return 0;
        }
        catch (System.ComponentModel.Win32Exception)
        {
            Console.WriteLine("Firewall setup cancelled or denied.");
            return 1;
        }
        catch (Exception ex)
        {
            Console.Error.WriteLine(ex.Message);
            return 1;
        }
    }
}
