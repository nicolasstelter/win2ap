using System.ComponentModel;
using System.Windows;
using TuneBladePi.App.Services;
using TuneBladePi.App.ViewModels;
using Wpf.Ui.Controls;
using TrayNotifyIcon = Wpf.Ui.Tray.Controls.NotifyIcon;

namespace TuneBladePi.App;

/// <summary>
/// Interaction logic for MainWindow.xaml. The window itself is a WPF-UI
/// <see cref="FluentWindow"/> (Mica backdrop, custom title bar); all behaviour
/// lives in the bound MainViewModel. This code-behind only owns the bits that are
/// intrinsically window-level: clean teardown on close, and the system-tray /
/// minimise-to-tray / start-up behaviour that needs direct window access.
/// </summary>
public partial class MainWindow : FluentWindow
{
    private bool _shuttingDown;   // teardown has started (guards Closing re-entrancy)
    private bool _forceClose;     // tray "Quit" asked for a real exit, not hide-to-tray

    public MainWindow()
    {
        // §7.1 — the window and every navigated page share this one view-model.
        DataContext = App.ViewModel;
        InitializeComponent();
        Loaded += OnLoaded;
        StateChanged += OnWindowStateChanged;
    }

    private async void OnLoaded(object sender, RoutedEventArgs e)
    {
        if (DataContext is not MainViewModel vm) return;

        // The tray context menu lives in its own popup tree; bind its commands by
        // pinning the menu's DataContext to the view-model explicitly.
        if (TrayIcon.Menu is not null)
            TrayIcon.Menu.DataContext = vm;

        // Tray "Open"/"Quit" entries call back into the window through these events.
        vm.ShowWindowRequested += ShowFromTray;
        vm.ExitRequested += ForceClose;

        // §7.5 — apply the persisted theme now (the window owns the handle "System"
        // needs to watch the OS) and re-apply whenever the user changes it.
        vm.ThemeChangeRequested += theme => ThemeService.Apply(theme, this);
        ThemeService.Apply(vm.SelectedTheme, this);

        // §7.1 — open on the now-playing destination (pages share App.ViewModel,
        // so this navigation only swaps which view of that state is on screen).
        RootNavigation.Navigate(typeof(Pages.NowPlayingPage), App.ViewModel);

        if (vm.StartMinimized)
        {
            if (vm.MinimizeToTray) HideToTray();
            else WindowState = WindowState.Minimized;
        }

        if (vm.AutoConnectOnStartup)
        {
            try { await vm.ConnectOnStartupAsync(); }
            catch { /* surfaced in the status line / log already */ }
        }
    }

    /// <summary>Minimising drops the window into the notification area when enabled.</summary>
    private void OnWindowStateChanged(object? sender, EventArgs e)
    {
        if (WindowState == WindowState.Minimized && DataContext is MainViewModel { MinimizeToTray: true })
            HideToTray();
    }

    private void HideToTray() => Hide();   // removed from screen + taskbar; tray icon remains

    /// <summary>Restore and focus the window from the tray (double-click or "Open").</summary>
    public void ShowFromTray()
    {
        Show();
        WindowState = WindowState.Normal;
        Activate();
        Topmost = true;     // nudge to the foreground…
        Topmost = false;    // …without actually staying on top
        Focus();
    }

    private void ForceClose()
    {
        _forceClose = true;
        Close();
    }

    private void TrayIcon_LeftDoubleClick(TrayNotifyIcon sender, RoutedEventArgs e) => ShowFromTray();

    /// <summary>
    /// Close semantics:
    ///  • minimise-to-tray on and not a real quit → hide, keep streaming in the tray;
    ///  • otherwise cancel this first pass, tear the live session down asynchronously,
    ///    then re-issue Close from a *fresh* dispatcher message. <c>_shuttingDown</c>
    ///    guards the second pass so it falls through to a real close.
    /// </summary>
    /// <remarks>
    /// This override is deliberately synchronous. An <c>async void</c> handler that
    /// awaits a task which completes synchronously (e.g. <c>ShutdownAsync</c> when no
    /// session is live) never yields, so the follow-up <c>Close()</c> runs re-entrantly
    /// inside WPF's closing pass and <see cref="System.Windows.Window.VerifyNotClosing"/>
    /// throws. Posting the real close via <see cref="System.Windows.Threading.Dispatcher.BeginInvoke(System.Delegate, object[])"/>
    /// guarantees it lands on a new message loop turn, never nested in this one.
    /// </remarks>
    protected override void OnClosing(CancelEventArgs e)
    {
        if (DataContext is not MainViewModel vm)
        {
            base.OnClosing(e);
            return;
        }

        // The X button (or Alt+F4) tucks the app into the tray instead of quitting,
        // unless the tray "Quit" entry asked for a genuine exit.
        if (!_forceClose && vm.MinimizeToTray)
        {
            e.Cancel = true;
            HideToTray();
            return;
        }

        if (!_shuttingDown)
        {
            _shuttingDown = true;
            e.Cancel = true;                 // veto this pass; we re-close after teardown
            _ = ShutdownThenCloseAsync(vm);
            return;
        }

        base.OnClosing(e);                   // second pass: teardown done, close for real
    }

    /// <summary>
    /// Disconnect the live session, then post a fresh <see cref="Window.Close"/> so it
    /// runs outside the cancelled closing pass (see <see cref="OnClosing"/> remarks).
    /// </summary>
    private async Task ShutdownThenCloseAsync(MainViewModel vm)
    {
        try { await vm.ShutdownAsync(); }
        catch { /* best-effort teardown — close regardless */ }
        _ = Dispatcher.BeginInvoke(new Action(Close));
    }

    /// <summary>Remove the tray icon promptly on a real exit (no lingering ghost).</summary>
    protected override void OnClosed(EventArgs e)
    {
        try { TrayIcon.Dispose(); }
        catch { /* already gone */ }
        base.OnClosed(e);
    }
}
