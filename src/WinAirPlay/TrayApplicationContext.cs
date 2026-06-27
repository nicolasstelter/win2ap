using TuneBladePi.Core.Audio;
using TuneBladePi.Core.Discovery;
using System.Diagnostics;

namespace WinAirPlay;

internal sealed class TrayApplicationContext : ApplicationContext
{
    private readonly NotifyIcon _tray;
    private readonly ContextMenuStrip _menu;
    private readonly ToolStripMenuItem _statusItem;
    private readonly ToolStripMenuItem _devicesMenu;
    private readonly ToolStripMenuItem _captureMenu;
    private readonly ToolStripMenuItem _stopItem;
    private readonly ToolStripMenuItem _muteItem;
    private readonly ToolStripMenuItem _firewallItem;
    private readonly SynchronizationContext _ui;
    private readonly AppSettings _settings;
    private AirPlayStreamSession? _session;
    private IReadOnlyList<RaopReceiver> _receivers = Array.Empty<RaopReceiver>();
    private string? _activeHost;

    public TrayApplicationContext()
    {
        _ui = SynchronizationContext.Current ?? new WindowsFormsSynchronizationContext();
        _settings = AppSettings.Load();

        _statusItem = new ToolStripMenuItem("WinAirPlay — idle") { Enabled = false };
        _devicesMenu = new ToolStripMenuItem("Stream to…");
        _captureMenu = new ToolStripMenuItem("Capture from…");
        _stopItem = new ToolStripMenuItem("Stop streaming", null, (_, _) => _ = StopStreamingAsync()) { Enabled = false };
        _muteItem = new ToolStripMenuItem("Mute PC speakers (may silence TV stream)")
        {
            CheckOnClick = true,
            Checked = _settings.MuteLocalSpeakers,
        };
        _firewallItem = new ToolStripMenuItem("Fix firewall (Apple TV UDP)…", null, (_, _) => FixFirewall());

        _menu = new ContextMenuStrip();
        _menu.Items.Add(_statusItem);
        _menu.Items.Add(new ToolStripSeparator());
        _menu.Items.Add(_devicesMenu);
        _menu.Items.Add(_captureMenu);
        _menu.Items.Add(_stopItem);
        _menu.Items.Add(new ToolStripSeparator());
        _menu.Items.Add(_muteItem);
        _menu.Items.Add(_firewallItem);
        _menu.Items.Add("Open log file…", null, (_, _) => OpenLogFile());
        _menu.Items.Add(new ToolStripSeparator());
        _menu.Items.Add("Refresh receivers", null, (_, _) => _ = RefreshReceiversAsync());
        _menu.Items.Add("Exit", null, (_, _) => ExitThread());

        _tray = new NotifyIcon
        {
            Icon = SystemIcons.Application,
            Text = "WinAirPlay",
            Visible = true,
            ContextMenuStrip = _menu,
        };
        _tray.DoubleClick += (_, _) => _ = StreamLastReceiverAsync();

        RebuildCaptureMenu();
        _ = RefreshReceiversAsync();
    }

    protected override void ExitThreadCore()
    {
        _tray.Visible = false;
        _tray.Dispose();
        _menu.Dispose();
        if (_session is not null)
            _session.StopAsync().GetAwaiter().GetResult();
        base.ExitThreadCore();
    }

    private async Task RefreshReceiversAsync()
    {
        SetStatus("Scanning for receivers…");
        _devicesMenu.DropDownItems.Clear();
        _devicesMenu.DropDownItems.Add(new ToolStripMenuItem("Scanning…") { Enabled = false });

        try
        {
            _receivers = await RaopDiscovery.DiscoverAsync(TimeSpan.FromSeconds(4));
        }
        catch (Exception ex)
        {
            _receivers = Array.Empty<RaopReceiver>();
            SetStatus($"Scan failed: {ex.Message}");
        }

        _ui.Post(_ => RebuildDeviceMenu(), null);
    }

    private void RebuildDeviceMenu()
    {
        _devicesMenu.DropDownItems.Clear();

        if (_receivers.Count == 0)
        {
            _devicesMenu.DropDownItems.Add(new ToolStripMenuItem("(no receivers found)") { Enabled = false });
            SetStatus("No AirPlay receivers found");
            return;
        }

        foreach (var r in _receivers)
        {
            var item = new ToolStripMenuItem($"{r.Name}  ({r.Host}:{r.Port})", null, (_, _) =>
                _ = StartStreamingAsync(r.Host, r.Port, r.Name));
            _devicesMenu.DropDownItems.Add(item);
        }

        _devicesMenu.DropDownItems.Add(new ToolStripSeparator());
        _devicesMenu.DropDownItems.Add("Refresh list", null, (_, _) => _ = RefreshReceiversAsync());

        if (!string.IsNullOrWhiteSpace(_settings.LastReceiverHost))
            SetStatus($"Ready — last: {_settings.LastReceiverName ?? _settings.LastReceiverHost}");
        else
            SetStatus("Ready — pick a receiver");
    }

    private async Task StreamLastReceiverAsync()
    {
        if (_session?.IsActive == true)
        {
            await StopStreamingAsync();
            return;
        }

        if (!string.IsNullOrWhiteSpace(_settings.LastReceiverHost))
        {
            await StartStreamingAsync(
                _settings.LastReceiverHost,
                _settings.LastReceiverPort,
                _settings.LastReceiverName ?? _settings.LastReceiverHost);
            return;
        }

        if (_receivers.Count == 1)
        {
            var r = _receivers[0];
            await StartStreamingAsync(r.Host, r.Port, r.Name);
            return;
        }

        _tray.ContextMenuStrip?.Show(Cursor.Position);
    }

    private async Task StartStreamingAsync(string host, int port, string name)
    {
        if (_session?.IsActive == true)
            await StopStreamingAsync();

        _settings.MuteLocalSpeakers = _muteItem.Checked;
        _settings.LastReceiverHost = host;
        _settings.LastReceiverPort = port;
        _settings.LastReceiverName = name;
        _settings.Save();

        _activeHost = host;
        _session = new AirPlayStreamSession();
        _session.LogLine += line => _ui.Post(_ => SetStatus(line), null);
        _session.PhaseChanged += phase => _ui.Post(_ => UpdateStreamingUi(phase), null);
        _session.NeedPin += receiverName => _ui.Post(_ => PromptForPin(receiverName), null);

        SetStatus($"Connecting to {name}…");
        _stopItem.Enabled = true;

        try
        {
            await _session.StartAsync(
                host, port, pin: null, name, _settings.MuteLocalSpeakers, _settings.RenderDeviceId, CancellationToken.None);
        }
        catch (Exception ex)
        {
            SetStatus($"Failed: {ex.Message}");
            _tray.ShowBalloonTip(4000, "WinAirPlay", ex.Message, ToolTipIcon.Error);
            await StopStreamingAsync();
        }
    }

    private void PromptForPin(string receiverName)
    {
        using var form = new PinPromptForm(receiverName);
        if (form.ShowDialog() != DialogResult.OK || form.PinCode.Length != 4)
            return;
        _ = _session?.SubmitPinAsync(form.PinCode);
    }

    private void RebuildCaptureMenu()
    {
        _captureMenu.DropDownItems.Clear();
        var devices = AudioDevices.ListRenderDevices();
        var selectedId = _settings.RenderDeviceId;

        foreach (var device in devices)
        {
            var isSelected = device.IsFollowDefault
                ? string.IsNullOrEmpty(selectedId)
                : device.Id == selectedId;
            var label = device.IsDefault && !device.IsFollowDefault
                ? $"{device.Name} (Windows default)"
                : device.Name;
            var item = new ToolStripMenuItem(label)
            {
                Checked = isSelected,
                CheckOnClick = false,
            };
            item.Click += (_, _) => SelectCaptureDevice(device);
            _captureMenu.DropDownItems.Add(item);
        }

        _captureMenu.DropDownItems.Add(new ToolStripSeparator());
        _captureMenu.DropDownItems.Add("Refresh list", null, (_, _) => RebuildCaptureMenu());
    }

    private void SelectCaptureDevice(RenderDevice device)
    {
        _settings.RenderDeviceId = device.IsFollowDefault ? null : device.Id;
        _settings.Save();
        RebuildCaptureMenu();
        var name = device.IsFollowDefault ? "Windows default output" : device.Name;
        SetStatus($"Capture source: {name}");
    }

    private async Task StopStreamingAsync()
    {
        if (_session is null)
            return;
        await _session.StopAsync();
        _session = null;
        _stopItem.Enabled = false;
        SetStatus("Stopped");
    }

    private void UpdateStreamingUi(StreamPhase phase)
    {
        _stopItem.Enabled = phase is StreamPhase.Pairing or StreamPhase.Streaming;
        if (phase is StreamPhase.Streaming)
        {
            _tray.Icon = SystemIcons.Shield;
            _tray.Text = $"WinAirPlay — streaming to {_settings.LastReceiverName}";
            _tray.ShowBalloonTip(3000, "WinAirPlay", "Streaming PC audio to Apple TV.", ToolTipIcon.Info);
        }
        else if (phase is StreamPhase.Idle or StreamPhase.Error)
        {
            _tray.Icon = SystemIcons.Application;
            _tray.Text = "WinAirPlay";
        }
    }

    private void OpenLogFile()
    {
        try
        {
            var path = AppPaths.LogFile;
            Directory.CreateDirectory(Path.GetDirectoryName(path)!);
            if (!File.Exists(path))
                File.WriteAllText(path, "(no log yet — start streaming first)\r\n");
            Process.Start(new ProcessStartInfo(path) { UseShellExecute = true });
        }
        catch (Exception ex)
        {
            MessageBox.Show(ex.Message, "WinAirPlay", MessageBoxButtons.OK, MessageBoxIcon.Warning);
        }
    }

    private void FixFirewall()
    {
        var host = _activeHost ?? _settings.LastReceiverHost;
        if (string.IsNullOrWhiteSpace(host))
        {
            MessageBox.Show("Stream to a receiver first, or pick one from the list.", "WinAirPlay",
                MessageBoxButtons.OK, MessageBoxIcon.Information);
            return;
        }

        try
        {
            AirPlayStreamSession.RequestFirewallRule(host);
        }
        catch (System.ComponentModel.Win32Exception)
        {
            MessageBox.Show("Firewall setup was cancelled.", "WinAirPlay",
                MessageBoxButtons.OK, MessageBoxIcon.Information);
        }
        catch (Exception ex)
        {
            MessageBox.Show(ex.Message, "WinAirPlay", MessageBoxButtons.OK, MessageBoxIcon.Warning);
        }
    }

    private void SetStatus(string text)
    {
        var shortText = text.Length > 64 ? text[..61] + "…" : text;
        _statusItem.Text = shortText;
        _tray.Text = shortText;
    }
}
