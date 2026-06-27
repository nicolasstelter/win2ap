using System.Diagnostics;
using System.Windows.Controls;
using System.Windows.Navigation;

namespace TuneBladePi.App.Pages;

/// <summary>
/// "Réglages" — stream tuning (latency, silence auto-pause), the behaviour toggles
/// (metadata, local-mute, test tone, auto-reconnect), the theme picker (§7.5), the
/// start-up / tray options and the "About" card (§9.4). Binds to the shared
/// <see cref="App.ViewModel"/>.
/// </summary>
public partial class SettingsPage : Page
{
    public SettingsPage()
    {
        InitializeComponent();
        DataContext = App.ViewModel;
    }

    /// <summary>Opens the project page in the user's default browser.</summary>
    private void OnRepositoryNavigate(object sender, RequestNavigateEventArgs e)
    {
        Process.Start(new ProcessStartInfo(e.Uri.AbsoluteUri) { UseShellExecute = true });
        e.Handled = true;
    }
}
