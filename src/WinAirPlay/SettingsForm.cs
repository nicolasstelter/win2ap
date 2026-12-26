using System.Diagnostics;
using TuneBladePi.Core.Audio;

namespace WinAirPlay;

internal sealed class SettingsForm : Form
{
    private const int ContentWidth = 408;
    private const int OuterPad = 16;

    private readonly AppSettings _settings;
    private readonly bool _streamingActive;
    private readonly string? _firewallHost;

    private ComboBox _presetBox = null!;
    private Label _presetHelp = null!;
    private NumericUpDown _delayMs = null!;
    private CheckBox _muteLocal = null!;
    private RadioButton _virtualOutput = null!;
    private RadioButton _directCapture = null!;
    private Label _cableStatus = null!;
    private LinkLabel _installCable = null!;
    private ListBox _captureDevices = null!;
    private Button _refreshAudio = null!;
    private CheckBox _startWithWindows = null!;
    private CheckBox _showInTaskbar = null!;
    private Button _firewall = null!;
    private Button _openLog = null!;

    private bool _startupLoaded;

    private static readonly (string Id, string Title, string Help)[] Presets =
    [
        ("balanced", "Balanced", "Default — iPhone-like stability on typical home Wi‑Fi."),
        ("fidelity", "Responsive", "Smallest buffer; lowest delay on a strong LAN."),
        ("stable", "Smooth", "Largest buffer; best when Wi‑Fi or the TV drops out."),
    ];

    public SettingsForm(AppSettings settings, bool streamingActive, string? firewallHost)
    {
        _settings = settings;
        _streamingActive = streamingActive;
        _firewallHost = firewallHost;

        Text = "win2ap — Settings";
        FormBorderStyle = FormBorderStyle.FixedDialog;
        MaximizeBox = false;
        MinimizeBox = false;
        StartPosition = FormStartPosition.CenterScreen;
        ClientSize = new Size(ContentWidth + OuterPad * 2, 640);
        ShowInTaskbar = true;
        AutoScroll = false;

        var body = new Panel
        {
            Location = new Point(OuterPad, OuterPad),
            Size = new Size(ContentWidth, 540),
            AutoScroll = true,
            Anchor = AnchorStyles.Top | AnchorStyles.Bottom | AnchorStyles.Left | AnchorStyles.Right,
        };

        var y = 0;
        body.Controls.Add(AddStreamingGroup(ref y));
        y += 8;
        body.Controls.Add(AddAudioGroup(ref y));
        y += 8;
        body.Controls.Add(AddAppGroup(ref y));
        y += 8;
        body.Controls.Add(AddDiagnosticsGroup(ref y));

        var cancel = new Button
        {
            Text = "Cancel",
            DialogResult = DialogResult.Cancel,
            Size = new Size(88, 32),
            Location = new Point(ClientSize.Width - OuterPad - 88, ClientSize.Height - OuterPad - 32),
            Anchor = AnchorStyles.Bottom | AnchorStyles.Right,
        };
        var save = new Button
        {
            Text = "Save",
            Size = new Size(88, 32),
            Location = new Point(cancel.Left - 96, cancel.Top),
            Anchor = AnchorStyles.Bottom | AnchorStyles.Right,
        };
        save.Click += (_, _) => OnSave();

        AcceptButton = save;
        CancelButton = cancel;
        Controls.Add(body);
        Controls.Add(cancel);
        Controls.Add(save);

        LoadAll();
        Shown += (_, _) => RefreshWindowsBackedCheckboxes();
    }

    private void RefreshWindowsBackedCheckboxes()
    {
        _startupLoaded = StartupRegistration.IsEnabled();
        _startWithWindows.Checked = _startupLoaded;
        _showInTaskbar.Checked = _settings.ShowInTaskbar;
    }

    private GroupBox AddStreamingGroup(ref int y)
    {
        const int height = 228;
        var box = new GroupBox
        {
            Text = "Streaming quality",
            Location = new Point(0, y),
            Size = new Size(ContentWidth, height),
        };
        y += height;

        var intro = new Label
        {
            Text = "Applies when you start or restart streaming.",
            Location = new Point(12, 24),
            Size = new Size(ContentWidth - 24, 32),
        };

        var presetLabel = new Label
        {
            Text = "Quality preset:",
            Location = new Point(12, 58),
            AutoSize = true,
        };

        _presetBox = new ComboBox
        {
            DropDownStyle = ComboBoxStyle.DropDownList,
            Location = new Point(12, 78),
            Size = new Size(ContentWidth - 24, 28),
        };
        foreach (var p in Presets)
            _presetBox.Items.Add(new PresetItem(p.Id, p.Title));
        _presetBox.SelectedIndexChanged += (_, _) => UpdatePresetHelp();

        _presetHelp = new Label
        {
            Location = new Point(12, 110),
            Size = new Size(ContentWidth - 24, 40),
            ForeColor = SystemColors.GrayText,
        };

        var delayLabel = new Label
        {
            Text = "Playback delay (ms):",
            Location = new Point(12, 156),
            AutoSize = true,
        };

        _delayMs = new NumericUpDown
        {
            Location = new Point(12, 176),
            Size = new Size(120, 28),
            Minimum = StreamingProfileResolver.MinDelayMs,
            Maximum = StreamingProfileResolver.MaxDelayMs,
            Increment = 10,
        };

        box.Controls.AddRange([intro, presetLabel, _presetBox, _presetHelp, delayLabel, _delayMs]);
        return box;
    }

    private GroupBox AddAudioGroup(ref int y)
    {
        const int height = 318;
        var box = new GroupBox
        {
            Text = "PC audio",
            Location = new Point(0, y),
            Size = new Size(ContentWidth, height),
        };
        y += height;

        _muteLocal = new CheckBox
        {
            Text = "Mute PC speakers (may silence TV stream)",
            Location = new Point(12, 24),
            Size = new Size(ContentWidth - 24, 24),
        };

        _virtualOutput = new RadioButton
        {
            Text = "Virtual output (VB-Cable)",
            Location = new Point(12, 52),
            Size = new Size(ContentWidth - 24, 24),
        };
        _directCapture = new RadioButton
        {
            Text = "Capture from Windows output",
            Location = new Point(12, 130),
            Size = new Size(ContentWidth - 24, 24),
        };
        _virtualOutput.CheckedChanged += (_, _) => UpdateAudioControls();
        _directCapture.CheckedChanged += (_, _) => UpdateAudioControls();

        _cableStatus = new Label
        {
            Location = new Point(28, 76),
            Size = new Size(ContentWidth - 40, 20),
            ForeColor = SystemColors.GrayText,
        };

        _installCable = new LinkLabel
        {
            Text = "Install VB-Cable…",
            Location = new Point(28, 98),
            AutoSize = true,
        };
        _installCable.LinkClicked += (_, _) =>
            Process.Start(new ProcessStartInfo(VirtualOutput.InstallUrl) { UseShellExecute = true });

        _captureDevices = new ListBox
        {
            Location = new Point(12, 156),
            Size = new Size(ContentWidth - 24, 100),
        };
        _captureDevices.SelectedIndexChanged += (_, _) =>
        {
            if (_captureDevices.SelectedIndex >= 0)
                _directCapture.Checked = true;
        };

        _refreshAudio = new Button
        {
            Text = "Refresh audio devices",
            Location = new Point(12, 262),
            AutoSize = true,
        };
        _refreshAudio.Click += (_, _) => RefreshCaptureList();

        box.Controls.AddRange([
            _muteLocal, _virtualOutput, _cableStatus, _installCable, _directCapture, _captureDevices, _refreshAudio,
        ]);
        return box;
    }

    private GroupBox AddAppGroup(ref int y)
    {
        const int height = 88;
        var box = new GroupBox
        {
            Text = "App",
            Location = new Point(0, y),
            Size = new Size(ContentWidth, height),
        };
        y += height;

        _startWithWindows = new CheckBox
        {
            Text = "Start with Windows",
            Location = new Point(12, 24),
            Size = new Size(ContentWidth - 24, 24),
        };
        _showInTaskbar = new CheckBox
        {
            Text = "Show in taskbar",
            Location = new Point(12, 50),
            Size = new Size(ContentWidth - 24, 24),
        };

        box.Controls.AddRange([_startWithWindows, _showInTaskbar]);
        return box;
    }

    private GroupBox AddDiagnosticsGroup(ref int y)
    {
        const int height = 92;
        var box = new GroupBox
        {
            Text = "Diagnostics",
            Location = new Point(0, y),
            Size = new Size(ContentWidth, height),
        };
        y += height;

        _firewall = new Button
        {
            Text = "Fix firewall (Apple TV UDP)…",
            Location = new Point(12, 24),
            AutoSize = true,
        };
        _firewall.Click += (_, _) => RunFirewallFix();
        _openLog = new Button
        {
            Text = "Open log file…",
            Location = new Point(12, 54),
            AutoSize = true,
        };
        _openLog.Click += (_, _) => OpenLogFile();

        box.Controls.AddRange([_firewall, _openLog]);
        return box;
    }

    private void LoadAll()
    {
        var preset = _settings.StreamingQualityPreset ?? "balanced";
        var index = 0;
        for (var i = 0; i < Presets.Length; i++)
        {
            if (Presets[i].Id.Equals(preset, StringComparison.OrdinalIgnoreCase))
            {
                index = i;
                break;
            }
        }

        _presetBox.SelectedIndex = index;
        _delayMs.Value = Math.Clamp(
            _settings.PlaybackDelayMs,
            StreamingProfileResolver.MinDelayMs,
            StreamingProfileResolver.MaxDelayMs);
        UpdatePresetHelp();

        _muteLocal.Checked = _settings.MuteLocalSpeakers;
        RefreshWindowsBackedCheckboxes();

        RefreshCaptureList();
        if (_settings.UseVirtualOutput)
            _virtualOutput.Checked = true;
        else
            _directCapture.Checked = true;
        SelectCaptureInList();
        UpdateAudioControls();
    }

    private void RefreshCaptureList()
    {
        var devices = AudioDevices.ListRenderDevices();
        _captureDevices.Items.Clear();
        foreach (var device in devices)
        {
            var label = device.IsDefault && !device.IsFollowDefault
                ? $"{device.Name} (Windows default)"
                : device.Name;
            _captureDevices.Items.Add(new CaptureItem(device, label));
        }

        UpdateCableUi();
        SelectCaptureInList();
    }

    private void UpdateCableUi()
    {
        var cable = VirtualOutput.FindVirtualCable();
        if (cable is null)
        {
            _cableStatus.Text = "VB-Cable not installed — virtual output unavailable.";
            _installCable.Visible = true;
            _virtualOutput.Enabled = false;
            if (_virtualOutput.Checked)
                _directCapture.Checked = true;
        }
        else
        {
            _cableStatus.Text = $"{cable.Name} installed.";
            _installCable.Visible = false;
            _virtualOutput.Enabled = true;
        }
    }

    private void SelectCaptureInList()
    {
        if (_captureDevices.Items.Count == 0)
            return;

        var selectedId = _settings.RenderDeviceId;
        for (var i = 0; i < _captureDevices.Items.Count; i++)
        {
            if (_captureDevices.Items[i] is not CaptureItem item)
                continue;
            var isSelected = item.Device.IsFollowDefault
                ? string.IsNullOrEmpty(selectedId)
                : item.Device.Id == selectedId;
            if (isSelected)
            {
                _captureDevices.SelectedIndex = i;
                return;
            }
        }

        _captureDevices.SelectedIndex = 0;
    }

    private void UpdateAudioControls()
    {
        _captureDevices.Enabled = _directCapture.Checked;
    }

    private void UpdatePresetHelp()
    {
        if (_presetBox.SelectedItem is PresetItem item)
            _presetHelp.Text = Presets.First(p => p.Id == item.Id).Help;
    }

    private void OnSave()
    {
        var delay = (int)_delayMs.Value;
        if (!StreamingProfileResolver.IsValidDelay(delay))
        {
            MessageBox.Show(
                $"Enter playback delay between {StreamingProfileResolver.MinDelayMs} and {StreamingProfileResolver.MaxDelayMs} ms.",
                "win2ap",
                MessageBoxButtons.OK,
                MessageBoxIcon.Warning);
            return;
        }

        var wantStartup = _startWithWindows.Checked;
        if (wantStartup != _startupLoaded && !StartupRegistration.Set(wantStartup))
        {
            _startWithWindows.Checked = StartupRegistration.IsEnabled();
            MessageBox.Show(
                wantStartup
                    ? "Windows could not add win2ap to startup. Your account may block startup changes (work/school policy), or the install path is unavailable."
                    : "Windows could not remove win2ap from startup. Try again or remove it from Settings → Apps → Startup.",
                "win2ap",
                MessageBoxButtons.OK,
                MessageBoxIcon.Warning);
            return;
        }

        var preset = _presetBox.SelectedItem is PresetItem pi ? pi.Id : "balanced";
        _settings.StreamingQualityPreset = preset;
        _settings.PlaybackDelayMs = delay;
        _settings.MuteLocalSpeakers = _muteLocal.Checked;
        _settings.ShowInTaskbar = _showInTaskbar.Checked;
        _settings.StartWithWindows = wantStartup;

        if (_virtualOutput.Checked && _virtualOutput.Enabled)
        {
            _settings.UseVirtualOutput = true;
            _settings.RenderDeviceId = null;
        }
        else if (_captureDevices.SelectedItem is CaptureItem cap)
        {
            _settings.UseVirtualOutput = false;
            _settings.RenderDeviceId = cap.Device.IsFollowDefault ? null : cap.Device.Id;
        }
        else
        {
            _settings.UseVirtualOutput = false;
            _settings.RenderDeviceId = null;
        }

        _settings.Save();
        _startupLoaded = wantStartup;

        if (_streamingActive)
        {
            MessageBox.Show(
                "Settings saved. Stop streaming and start again for quality, delay, and audio routing changes to take effect.",
                "win2ap",
                MessageBoxButtons.OK,
                MessageBoxIcon.Information);
        }

        DialogResult = DialogResult.OK;
        Close();
    }

    private void RunFirewallFix()
    {
        if (string.IsNullOrWhiteSpace(_firewallHost))
        {
            MessageBox.Show("Stream to a receiver first, or pick one from the tray menu.", "win2ap",
                MessageBoxButtons.OK, MessageBoxIcon.Information);
            return;
        }

        try
        {
            AirPlayStreamSession.RequestFirewallRule(_firewallHost);
        }
        catch (System.ComponentModel.Win32Exception)
        {
            MessageBox.Show("Firewall setup was cancelled.", "win2ap",
                MessageBoxButtons.OK, MessageBoxIcon.Information);
        }
        catch (Exception ex)
        {
            MessageBox.Show(ex.Message, "win2ap", MessageBoxButtons.OK, MessageBoxIcon.Warning);
        }
    }

    private static void OpenLogFile()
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
            MessageBox.Show(ex.Message, "win2ap", MessageBoxButtons.OK, MessageBoxIcon.Warning);
        }
    }

    private sealed class PresetItem(string id, string title)
    {
        public string Id { get; } = id;
        public override string ToString() => title;
    }

    private sealed class CaptureItem(RenderDevice device, string label)
    {
        public RenderDevice Device { get; } = device;
        public override string ToString() => label;
    }
}