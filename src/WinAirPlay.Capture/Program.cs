using System.Diagnostics;
using TuneBladePi.Core.Audio;

// Captures system audio and writes raw PCM (s16le, 44100 Hz, stereo) to stdout.
// Each write is exactly one RAOP frame (352 samples × 2 channels), paced to real time.

var sampleRate = 44100;
const int samplesPerFrame = 352 * 2;
const int frameSamples = 352;
var stdout = Console.OpenStandardOutput();
using var cts = new CancellationTokenSource();
Console.CancelKeyPress += (_, e) =>
{
    e.Cancel = true;
    cts.Cancel();
};

var source = new WasapiLoopbackSource(sampleRate, renderDeviceId: null);
source.Log += m => Console.Error.WriteLine($"[capture] {m}");
source.Start();

var pcm = new short[samplesPerFrame];
var frameTicks = (long)(Stopwatch.Frequency * (double)frameSamples / sampleRate);
var nextTick = Stopwatch.GetTimestamp();

Console.Error.WriteLine("Capturing system audio (44100 Hz stereo, 352-sample frames)…");

try
{
    while (!cts.Token.IsCancellationRequested)
    {
        source.ReadPcm16(pcm, 0, samplesPerFrame);
        var bytes = new byte[samplesPerFrame * 2];
        Buffer.BlockCopy(pcm, 0, bytes, 0, bytes.Length);
        stdout.Write(bytes, 0, bytes.Length);
        stdout.Flush();

        nextTick += frameTicks;
        var waitTicks = nextTick - Stopwatch.GetTimestamp();
        if (waitTicks > 0)
        {
            var waitMs = waitTicks * 1000 / Stopwatch.Frequency;
            if (waitMs > 0)
                Thread.Sleep((int)Math.Min(waitMs, 50));
        }
        else if (waitTicks < -frameTicks * 4)
        {
            // Fell far behind — re-anchor to avoid a permanent catch-up storm.
            nextTick = Stopwatch.GetTimestamp();
        }
    }
}
catch (OperationCanceledException) { }
finally
{
    source.Stop();
    source.Dispose();
}
