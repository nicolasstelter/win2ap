using System.Windows.Controls;

namespace TuneBladePi.App.Pages;

/// <summary>
/// "Lecture en cours" — the now-playing hero (cover art, track, stereo VU), the
/// connection status/actions and the volume control. Shares the app-wide
/// <see cref="App.ViewModel"/> so its live bindings stay in sync with every other page.
/// </summary>
public partial class NowPlayingPage : Page
{
    public NowPlayingPage()
    {
        InitializeComponent();
        DataContext = App.ViewModel;
    }
}
