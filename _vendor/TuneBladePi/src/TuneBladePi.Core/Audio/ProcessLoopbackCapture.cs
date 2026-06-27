using System.Runtime.InteropServices;
using NAudio.Wave;

namespace TuneBladePi.Core.Audio;

/// <summary>
/// Captures the audio rendered by a single process (and its child processes) using
/// the Windows <em>process loopback</em> API — the same mechanism the Game Bar uses
/// to record one app. It activates a virtual loopback <c>IAudioClient</c> for a target
/// PID via <c>ActivateAudioInterfaceAsync</c>, then pumps captured packets out through
/// <see cref="DataAvailable"/> as 16-bit / 44.1 kHz / stereo PCM (the engine converts
/// the app's native format for us via <c>AUTOCONVERTPCM</c>).
///
/// <para><b>Availability.</b> The process-loopback API exists only on Windows 10 build
/// 20348 (21H2) / Windows 11 and newer; <see cref="Start"/> throws
/// <see cref="PlatformNotSupportedException"/> on older systems.</para>
///
/// <para><b>Threading.</b> Every COM call — activation, init, the capture pump and
/// teardown — runs on a single dedicated MTA thread. That keeps the activation
/// completion callback from marshalling back to a (possibly blocked) STA caller, the
/// classic apartment deadlock. <see cref="Start"/> blocks only until that thread has
/// either gone live or failed, so a failure surfaces synchronously to the caller.</para>
/// </summary>
public sealed class ProcessLoopbackCapture : IDisposable
{
    // Output (and capture) format: the engine resamples the app's native mix to this
    // for us, so the downstream pipeline matches WasapiLoopbackSource's target.
    private const int Rate = 44100, Bits = 16, Ch = 2;
    private const int BlockAlign = Ch * (Bits / 8);

    private readonly uint _pid;
    private readonly WaveFormat _format = new(Rate, Bits, Ch);

    private Thread? _thread;
    private volatile bool _stop;
    private byte[] _scratch = [];

    /// <summary>Raised on the capture thread with each block of PCM (same contract as NAudio's IWaveIn).</summary>
    public event EventHandler<WaveInEventArgs>? DataAvailable;

    /// <summary>Optional diagnostics.</summary>
    public event Action<string>? Log;

    /// <summary>The PCM format presented to <see cref="DataAvailable"/> (44.1 kHz / 16-bit / stereo).</summary>
    public WaveFormat WaveFormat => _format;

    public ProcessLoopbackCapture(uint processId) => _pid = processId;

    /// <summary>
    /// Stand up the capture and start delivering packets. Blocks until the capture is
    /// live (or rethrows the first-chance failure on this thread). Throws
    /// <see cref="PlatformNotSupportedException"/> on Windows versions without the API.
    /// </summary>
    public void Start()
    {
        if (!AudioSessions.IsPerAppCaptureSupported)
            throw new PlatformNotSupportedException(
                "La capture par application nécessite Windows 11 (ou Windows 10 21H2 / build 20348 et ultérieur).");

        if (_thread is not null) return;

        using var ready = new ManualResetEventSlim(false);
        Exception? startError = null;

        _thread = new Thread(() => CaptureThread(ready, ref startError))
        {
            Name = "TuneBladePi process-loopback",
            IsBackground = true,
        };
        _thread.SetApartmentState(ApartmentState.MTA);
        _thread.Start();

        ready.Wait();
        if (startError is not null)
        {
            _thread = null;
            throw startError;
        }
    }

    public void Stop()
    {
        _stop = true;
        var t = _thread;
        _thread = null;
        if (t is not null && t.IsAlive && t != Thread.CurrentThread)
            t.Join(2000);
    }

    public void Dispose() => Stop();

    // ----------------------------------------------------------------------------

    private void CaptureThread(ManualResetEventSlim ready, ref Exception? startError)
    {
        IAudioClient? client = null;
        IAudioCaptureClient? capture = null;
        AutoResetEvent? bufferReady = null;
        bool signalled = false;

        try
        {
            client = ActivateProcessLoopbackClient(_pid);

            IntPtr fmt = WaveFormat.MarshalToPtr(_format);
            try
            {
                const uint flags =
                    AUDCLNT_STREAMFLAGS_LOOPBACK |
                    AUDCLNT_STREAMFLAGS_EVENTCALLBACK |
                    AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM |
                    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
                const long hns100Ms = 1_000_000;   // 100 ms requested buffer (REFERENCE_TIME)
                Check(client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, hns100Ms, 0, fmt, IntPtr.Zero),
                    "IAudioClient.Initialize");
            }
            finally { Marshal.FreeHGlobal(fmt); }

            bufferReady = new AutoResetEvent(false);
            Check(client.SetEventHandle(bufferReady.SafeWaitHandle.DangerousGetHandle()), "SetEventHandle");

            var iidCapture = IID_IAudioCaptureClient;
            Check(client.GetService(ref iidCapture, out object svc), "GetService(IAudioCaptureClient)");
            capture = (IAudioCaptureClient)svc;

            Check(client.Start(), "IAudioClient.Start");
            Log?.Invoke($"Process-loopback capture started for PID {_pid}.");
        }
        catch (Exception ex)
        {
            startError = ex;
            SafeStop(client, capture, bufferReady);
            ready.Set();
            return;
        }

        ready.Set();   // live — unblock Start()
        signalled = true;

        try
        {
            PumpLoop(capture!, bufferReady!);
        }
        catch (Exception ex)
        {
            Log?.Invoke($"Process-loopback capture ended: {ex.Message}");
        }
        finally
        {
            SafeStop(client, capture, bufferReady);
            if (!signalled) ready.Set();
        }
    }

    /// <summary>Drain captured packets until <see cref="Stop"/> is requested.</summary>
    private void PumpLoop(IAudioCaptureClient capture, AutoResetEvent bufferReady)
    {
        while (!_stop)
        {
            // Event-driven, but with a timeout so Stop() is always honoured promptly.
            bufferReady.WaitOne(200);

            while (!_stop)
            {
                int hr = capture.GetNextPacketSize(out uint packetFrames);
                if (hr != 0 || packetFrames == 0) break;

                hr = capture.GetBuffer(out IntPtr data, out uint frames, out uint flags, out _, out _);
                if (hr != 0 || frames == 0)
                {
                    if (frames > 0) capture.ReleaseBuffer(frames);
                    break;
                }

                int bytes = (int)frames * BlockAlign;
                if (_scratch.Length < bytes) _scratch = new byte[bytes];

                if ((flags & AUDCLNT_BUFFERFLAGS_SILENT) != 0)
                    Array.Clear(_scratch, 0, bytes);   // silent packet → emit zeros, keep cadence
                else
                    Marshal.Copy(data, _scratch, 0, bytes);

                capture.ReleaseBuffer(frames);

                DataAvailable?.Invoke(this, new WaveInEventArgs(_scratch, bytes));
            }
        }
    }

    /// <summary>
    /// Activate a process-loopback <c>IAudioClient</c> for <paramref name="pid"/>. Runs
    /// on the (MTA) capture thread, so the completion callback never marshals across
    /// apartments.
    /// </summary>
    private IAudioClient ActivateProcessLoopbackClient(uint pid)
    {
        var acParams = new AudioClientActivationParams
        {
            ActivationType = AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            TargetProcessId = pid,
            ProcessLoopbackMode = PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
        };

        IntPtr paramBlob = Marshal.AllocHGlobal(Marshal.SizeOf<AudioClientActivationParams>());
        IntPtr propVariant = BuildBlobPropVariant(paramBlob, acParams);

        try
        {
            using var done = new ManualResetEventSlim(false);
            var handler = new ActivationHandler(done);
            var iid = IID_IAudioClient;

            ActivateAudioInterfaceAsync(
                VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, ref iid, propVariant, handler, out var op);

            done.Wait(10_000);

            Check(op.GetActivateResult(out int activateHr, out object iface), "GetActivateResult");
            Check(activateHr, "ActivateAudioInterfaceAsync");
            return (IAudioClient)iface;
        }
        finally
        {
            FreeBlobPropVariant(propVariant, paramBlob);
        }
    }

    private static void SafeStop(IAudioClient? client, IAudioCaptureClient? capture, AutoResetEvent? ev)
    {
        if (client is not null) { try { client.Stop(); } catch { /* ignore */ } }
        if (capture is not null) { try { Marshal.FinalReleaseComObject(capture); } catch { /* ignore */ } }
        if (client is not null) { try { Marshal.FinalReleaseComObject(client); } catch { /* ignore */ } }
        ev?.Dispose();
    }

    private static void Check(int hr, string what)
    {
        if (hr < 0) throw Marshal.GetExceptionForHR(hr) ?? new COMException(what, hr);
    }

    // ---- PROPVARIANT (VT_BLOB) plumbing for the activation params ----------------

    /// <summary>
    /// Build a heap <c>PROPVARIANT</c> of type <c>VT_BLOB</c> wrapping the activation
    /// params. Field offsets are pointer-size aware (the blob's data pointer is aligned
    /// after the 4-byte cbSize), so this is correct on both x64 and x86.
    /// </summary>
    private static IntPtr BuildBlobPropVariant(IntPtr paramBlob, AudioClientActivationParams acParams)
    {
        Marshal.StructureToPtr(acParams, paramBlob, false);

        const int unionOffset = 8;                       // after vt(2) + 3 reserved words
        int cbSizeOffset = unionOffset;                  // ULONG cbSize
        int pBlobOffset = unionOffset + IntPtr.Size;     // PVOID pBlobData (pointer-aligned)
        int size = pBlobOffset + IntPtr.Size;

        IntPtr pv = Marshal.AllocHGlobal(size);
        for (int i = 0; i < size; i++) Marshal.WriteByte(pv, i, 0);
        Marshal.WriteInt16(pv, 0, unchecked((short)VT_BLOB));
        Marshal.WriteInt32(pv, cbSizeOffset, Marshal.SizeOf<AudioClientActivationParams>());
        Marshal.WriteIntPtr(pv, pBlobOffset, paramBlob);
        return pv;
    }

    private static void FreeBlobPropVariant(IntPtr propVariant, IntPtr paramBlob)
    {
        if (propVariant != IntPtr.Zero) Marshal.FreeHGlobal(propVariant);
        if (paramBlob != IntPtr.Zero) Marshal.FreeHGlobal(paramBlob);
    }

    // ---- Native constants / structs ---------------------------------------------

    private const string VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK = "VAD\\Process_Loopback";

    private const int AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK = 1;
    private const int PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE = 0;

    private const int AUDCLNT_SHAREMODE_SHARED = 0;
    private const uint AUDCLNT_STREAMFLAGS_LOOPBACK = 0x00020000;
    private const uint AUDCLNT_STREAMFLAGS_EVENTCALLBACK = 0x00040000;
    private const uint AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM = 0x80000000;
    private const uint AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY = 0x08000000;
    private const uint AUDCLNT_BUFFERFLAGS_SILENT = 0x2;

    private const ushort VT_BLOB = 0x0041;

    private static Guid IID_IAudioClient = new("1CB9AD4C-DBFA-4C32-B178-C2F568A703B2");
    private static Guid IID_IAudioCaptureClient = new("C8ADBD64-E71E-48A0-A4DE-185C395CD317");

    [StructLayout(LayoutKind.Sequential)]
    private struct AudioClientActivationParams
    {
        public int ActivationType;
        public uint TargetProcessId;
        public int ProcessLoopbackMode;
    }

    [DllImport("Mmdevapi.dll", ExactSpelling = true, PreserveSig = false)]
    private static extern void ActivateAudioInterfaceAsync(
        [MarshalAs(UnmanagedType.LPWStr)] string deviceInterfacePath,
        [In] ref Guid riid,
        [In] IntPtr activationParams,
        IActivateAudioInterfaceCompletionHandler completionHandler,
        out IActivateAudioInterfaceAsyncOperation activationOperation);

    /// <summary>Minimal completion handler: just signal the waiting capture thread.</summary>
    private sealed class ActivationHandler(ManualResetEventSlim done) : IActivateAudioInterfaceCompletionHandler
    {
        public int ActivateCompleted(IActivateAudioInterfaceAsyncOperation activateOperation)
        {
            done.Set();
            return 0;
        }
    }
}

// ---- COM interface declarations (vtable order is significant) --------------------

[ComImport, Guid("41D949AB-9862-444A-80F6-C261334DA5EB"),
 InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
internal interface IActivateAudioInterfaceCompletionHandler
{
    [PreserveSig] int ActivateCompleted(IActivateAudioInterfaceAsyncOperation activateOperation);
}

[ComImport, Guid("72A22D78-CDE4-431D-B8CC-843A71199B6D"),
 InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
internal interface IActivateAudioInterfaceAsyncOperation
{
    [PreserveSig] int GetActivateResult(out int activateResult,
        [MarshalAs(UnmanagedType.IUnknown)] out object activatedInterface);
}

[ComImport, Guid("1CB9AD4C-DBFA-4C32-B178-C2F568A703B2"),
 InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
internal interface IAudioClient
{
    [PreserveSig] int Initialize(int shareMode, uint streamFlags, long hnsBufferDuration,
        long hnsPeriodicity, IntPtr pFormat, IntPtr audioSessionGuid);
    [PreserveSig] int GetBufferSize(out uint numBufferFrames);
    [PreserveSig] int GetStreamLatency(out long latency);
    [PreserveSig] int GetCurrentPadding(out uint numPaddingFrames);
    [PreserveSig] int IsFormatSupported(int shareMode, IntPtr pFormat, out IntPtr closestMatch);
    [PreserveSig] int GetMixFormat(out IntPtr deviceFormat);
    [PreserveSig] int GetDevicePeriod(out long defaultPeriod, out long minimumPeriod);
    [PreserveSig] int Start();
    [PreserveSig] int Stop();
    [PreserveSig] int Reset();
    [PreserveSig] int SetEventHandle(IntPtr eventHandle);
    [PreserveSig] int GetService(ref Guid riid, [MarshalAs(UnmanagedType.IUnknown)] out object ppv);
}

[ComImport, Guid("C8ADBD64-E71E-48A0-A4DE-185C395CD317"),
 InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
internal interface IAudioCaptureClient
{
    [PreserveSig] int GetBuffer(out IntPtr data, out uint numFramesToRead, out uint flags,
        out ulong devicePosition, out ulong qpcPosition);
    [PreserveSig] int ReleaseBuffer(uint numFramesRead);
    [PreserveSig] int GetNextPacketSize(out uint numFramesInNextPacket);
}
