using TuneBladePi.Core.AirPlay;
using TuneBladePi.Core.Configuration;
using TuneBladePi.Core.Discovery;

// Headless smoke test: handshake + stream the built-in sine tone to the Pi.
// Usage: LiveTest [host] [seconds]
//        LiveTest discover               (mDNS scan for _raop._tcp receivers)
//        LiveTest test [host] [port]     (connection probe, no streaming)
//        LiveTest capture [host] [secs]  (stream real loopback audio: exercises
//                                         the WASAPI pipeline + drift resampler)
if (args.Length > 0 && args[0].Equals("discover", StringComparison.OrdinalIgnoreCase))
{
    Console.WriteLine("== TuneBladePi mDNS scan for AirPlay receivers (3s) ==");
    var receivers = await RaopDiscovery.DiscoverAsync(TimeSpan.FromSeconds(3));
    foreach (var r in receivers)
        Console.WriteLine($"  • {r.Display}");
    Console.WriteLine(receivers.Count == 0
        ? "RESULT: no receivers found."
        : $"RESULT: OK — {receivers.Count} receiver(s) found.");
    return receivers.Count == 0 ? 1 : 0;
}

if (args.Length > 0 && args[0].Equals("test", StringComparison.OrdinalIgnoreCase))
{
    var thost = args.Length > 1 ? args[1] : "192.168.129.12";
    var tport = args.Length > 2 && int.TryParse(args[2], out var p) ? p : 5000;
    Console.WriteLine($"== TuneBladePi connection test → {thost}:{tport} ==");
    var r = await ConnectionTester.TestAsync(thost, tport);
    Console.WriteLine($"RESULT: {(r.Ok ? "OK" : "FAIL")} — {r.Message}");
    return r.Ok ? 0 : 1;
}

// "capture" streams the real system mix (WASAPI loopback + §2.3 drift resampler)
// instead of the sine tone; everything else is identical.
bool useTone = true;
if (args.Length > 0 && args[0].Equals("capture", StringComparison.OrdinalIgnoreCase))
{
    useTone = false;
    args = args[1..];
}

var host = args.Length > 0 ? args[0] : "192.168.129.12";
var seconds = args.Length > 1 && int.TryParse(args[1], out var s) ? s : (useTone ? 6 : 25);

var settings = new StreamSettings
{
    ReceiverHost = host,
    UseTestTone = useTone,    // tone is safe; capture sends real system audio
    VolumeDb = -30.0,         // quiet
};

Console.WriteLine($"== TuneBladePi live test → {host}:{settings.RtspPort}, {seconds}s {(useTone ? "test tone" : "system-audio capture")} ==");

using var session = new AirPlaySession(settings);
var done = new TaskCompletionSource<bool>();

session.Log += line => Console.WriteLine($"  [log] {line}");
session.StateChanged += (_, e) =>
{
    Console.WriteLine($"  [state] {e.State}  {e.Message}");
    if (e.State is AirPlayState.Error) done.TrySetResult(false);
    if (e.State is AirPlayState.Streaming) done.TrySetResult(true);
};

await session.ConnectAsync();

var ok = await Task.WhenAny(done.Task, Task.Delay(8000)) == done.Task && done.Task.Result;
if (!ok)
{
    Console.WriteLine("RESULT: handshake FAILED (did not reach Streaming).");
    await session.DisconnectAsync();
    return 1;
}

Console.WriteLine($"RESULT: streaming. Holding {seconds}s…");

// Push a deterministic fake "now playing" so we can confirm the metadata
// channel reaches the Pi (title/artist/album + cover art + progress).
var png = Convert.FromBase64String(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAAC0lEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==");
await session.PublishMetadataAsync(new TuneBladePi.Core.Metadata.TrackMetadata
{
    Title = "TuneBladePi Test Track",
    Artist = "TuneBladePi",
    Album = "Live Verification",
    Artwork = png,
    Duration = TimeSpan.FromSeconds(seconds + 200),
    Position = TimeSpan.FromSeconds(5),
    IsPlaying = true,
});
Console.WriteLine("RESULT: pushed test metadata + art.");

await Task.Delay(seconds * 1000);
await session.DisconnectAsync();
Console.WriteLine("RESULT: OK — disconnected cleanly.");
return 0;
