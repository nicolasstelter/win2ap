using System.Windows;
using System.Windows.Threading;
using TuneBladePi.App.Services;
using TuneBladePi.App.ViewModels;

namespace TuneBladePi.App;

/// <summary>
/// Application entry point. Owns the single-instance guard (so a second launch
/// re-focuses the running copy) and the global crash handlers (so an unhandled
/// exception is logged and surfaced in a friendly dialog instead of silently
/// killing the process).
/// </summary>
public partial class App : Application
{
    /// <summary>
    /// The single, app-wide view-model. Created once at start-up and shared by the
    /// main window and every navigated page (§7.1) so live state — VU levels, the
    /// now-playing track, the connection — stays consistent as the user moves
    /// between the navigation destinations.
    /// </summary>
    public static MainViewModel ViewModel { get; private set; } = null!;

    protected override void OnStartup(StartupEventArgs e)
    {
        // §1.8 — only one sender at a time. A second launch focuses the first and quits.
        if (!SingleInstance.TryAcquire())
        {
            SingleInstance.ActivateExisting();
            Shutdown();
            return;
        }

        // §1.7 — catch everything that would otherwise terminate the process unseen.
        DispatcherUnhandledException += OnDispatcherUnhandledException;
        AppDomain.CurrentDomain.UnhandledException += OnDomainUnhandledException;
        TaskScheduler.UnobservedTaskException += OnUnobservedTaskException;

        base.OnStartup(e);

        // Build the shared view-model before the window so every page can bind to it.
        ViewModel = new MainViewModel();
        new MainWindow().Show();
    }

    // UI-thread exceptions: log, keep the app alive, tell the user where the report is.
    private void OnDispatcherUnhandledException(object sender, DispatcherUnhandledExceptionEventArgs e)
    {
        AppLog.WriteCrash("Dispatcher", e.Exception);
        e.Handled = true;
        ShowCrashDialog(e.Exception);
    }

    // Background-thread exceptions are fatal to the CLR; the best we can do is log.
    private void OnDomainUnhandledException(object sender, UnhandledExceptionEventArgs e)
    {
        if (e.ExceptionObject is Exception ex)
            AppLog.WriteCrash("AppDomain", ex);
    }

    // Faulted Tasks nobody awaited: log and mark observed so they don't escalate.
    private void OnUnobservedTaskException(object? sender, UnobservedTaskExceptionEventArgs e)
    {
        AppLog.WriteCrash("Task", e.Exception);
        e.SetObserved();
    }

    private static void ShowCrashDialog(Exception ex)
    {
        try
        {
            MessageBox.Show(
                "TuneBladePi a rencontré un problème inattendu mais reste ouvert.\n\n" +
                $"Détail : {ex.Message}\n\n" +
                $"Un rapport a été enregistré dans :\n{AppLog.CrashLogPath}",
                "TuneBladePi",
                MessageBoxButton.OK,
                MessageBoxImage.Warning);
        }
        catch
        {
            // If even the dialog fails, the log entry above is our record of the crash.
        }
    }
}
