using System.Windows.Controls;

namespace TuneBladePi.App.Pages;

/// <summary>
/// "Appareils" — choosing where the audio goes: discovered AirPlay receivers (mDNS,
/// §2.1), the Pi's address and RTSP port, the sender name, and which Windows output
/// device is captured. Binds to the shared <see cref="App.ViewModel"/>.
/// </summary>
public partial class DevicesPage : Page
{
    public DevicesPage()
    {
        InitializeComponent();
        DataContext = App.ViewModel;
    }
}
