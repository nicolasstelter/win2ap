using System.Runtime.InteropServices;
using NAudio.CoreAudioApi;

namespace WinAirPlay;

/// <summary>
/// Switches the Windows default playback endpoint via the undocumented PolicyConfig COM API.
/// </summary>
internal static class DefaultAudioDevice
{
    private enum ERole
    {
        eConsole = 0,
        eMultimedia = 1,
        eCommunications = 2,
    }

    [ComImport]
    [Guid("870af99c-171d-4f9e-af0d-e63df40c2bc9")]
    private class PolicyConfigClient;

    [Guid("f8679f50-850a-41cf-9c72-430f290290c8")]
    [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface IPolicyConfig
    {
        [PreserveSig] int Unused1();
        [PreserveSig] int Unused2();
        [PreserveSig] int Unused3();
        [PreserveSig] int Unused4();
        [PreserveSig] int Unused5();
        [PreserveSig] int Unused6();
        [PreserveSig] int Unused7();
        [PreserveSig] int Unused8();
        [PreserveSig] int Unused9();
        [PreserveSig] int Unused10();
        [PreserveSig] int SetDefaultEndpoint(
            [MarshalAs(UnmanagedType.LPWStr)] string deviceId,
            ERole role);
    }

    public static string? GetDefaultRenderId()
    {
        try
        {
            using var en = new MMDeviceEnumerator();
            using var device = en.GetDefaultAudioEndpoint(DataFlow.Render, Role.Multimedia);
            return device.ID;
        }
        catch
        {
            return null;
        }
    }

    public static bool TrySetDefaultRender(string deviceId, out string? error)
    {
        error = null;
        try
        {
            var policy = (IPolicyConfig)new PolicyConfigClient();
            foreach (ERole role in Enum.GetValues<ERole>())
            {
                var hr = policy.SetDefaultEndpoint(deviceId, role);
                if (hr != 0)
                {
                    error = $"SetDefaultEndpoint failed (0x{hr:X8})";
                    return false;
                }
            }

            return true;
        }
        catch (Exception ex)
        {
            error = ex.Message;
            return false;
        }
    }
}
