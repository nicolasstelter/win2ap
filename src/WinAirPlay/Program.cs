namespace WinAirPlay;

internal static class Program
{
    [STAThread]
    private static int Main(string[] args)
    {
        // No args → tray app. Pass subcommands for CLI (stream, discover, …).
        if (args.Length == 0)
        {
            if (!SingleInstance.TryAcquire())
                return 0;

            ApplicationConfiguration.Initialize();
            Application.Run(new TrayApplicationContext());
            return 0;
        }

        return CliHost.RunAsync(args).GetAwaiter().GetResult();
    }
}
