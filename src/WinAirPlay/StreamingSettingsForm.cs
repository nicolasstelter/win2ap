namespace WinAirPlay;

internal sealed class StreamingSettingsForm : Form
{
    private readonly AppSettings _settings;
    private readonly bool _streamingActive;
    private readonly ComboBox _presetBox;
    private readonly Label _presetHelp;
    private readonly NumericUpDown _delayMs;
    private readonly Button _save;
    private readonly Button _cancel;

    private static readonly (string Id, string Title, string Help)[] Presets =
    [
        ("balanced", "Balanced", "Good default for most home networks."),
        ("fidelity", "Responsive", "Less buffering; best on a strong Wi‑Fi signal."),
        ("stable", "Smooth", "Extra buffering; fewer dropouts on busy Wi‑Fi."),
    ];

    public StreamingSettingsForm(AppSettings settings, bool streamingActive)
    {
        _settings = settings;
        _streamingActive = streamingActive;

        Text = "win2ap — Streaming quality";
        FormBorderStyle = FormBorderStyle.FixedDialog;
        MaximizeBox = false;
        MinimizeBox = false;
        StartPosition = FormStartPosition.CenterScreen;
        ClientSize = new Size(400, 280);
        ShowInTaskbar = true;

        var intro = new Label
        {
            AutoSize = false,
            Location = new Point(16, 12),
            Size = new Size(368, 40),
            Text = "Applies when you start or restart streaming.",
        };

        var presetLabel = new Label
        {
            AutoSize = true,
            Location = new Point(16, 58),
            Text = "Quality preset:",
        };

        _presetBox = new ComboBox
        {
            DropDownStyle = ComboBoxStyle.DropDownList,
            Location = new Point(16, 80),
            Size = new Size(368, 28),
        };
        foreach (var p in Presets)
            _presetBox.Items.Add(new PresetItem(p.Id, p.Title));
        _presetBox.SelectedIndexChanged += (_, _) => UpdatePresetHelp();

        _presetHelp = new Label
        {
            AutoSize = false,
            Location = new Point(16, 112),
            Size = new Size(368, 36),
            ForeColor = SystemColors.GrayText,
        };

        var delayLabel = new Label
        {
            AutoSize = true,
            Location = new Point(16, 156),
            Text = "Playback delay (ms):",
        };

        _delayMs = new NumericUpDown
        {
            Location = new Point(16, 178),
            Size = new Size(120, 28),
            Minimum = StreamingProfileResolver.MinDelayMs,
            Maximum = StreamingProfileResolver.MaxDelayMs,
            Increment = 10,
        };

        var delayHelp = new Label
        {
            AutoSize = false,
            Location = new Point(144, 178),
            Size = new Size(240, 40),
            ForeColor = SystemColors.GrayText,
            Text = $"Schedule lead {StreamingProfileResolver.MinDelayMs}–{StreamingProfileResolver.MaxDelayMs} ms for sync or stability.",
        };

        _save = new Button
        {
            Text = "Save",
            Location = new Point(208, 232),
            Size = new Size(80, 32),
        };
        _save.Click += (_, _) => OnSave();

        _cancel = new Button
        {
            Text = "Cancel",
            DialogResult = DialogResult.Cancel,
            Location = new Point(296, 232),
            Size = new Size(80, 32),
        };

        AcceptButton = _save;
        CancelButton = _cancel;
        Controls.AddRange([
            intro, presetLabel, _presetBox, _presetHelp, delayLabel, _delayMs, delayHelp, _save, _cancel,
        ]);

        LoadFromSettings();
    }

    private void LoadFromSettings()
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
    }

    private void UpdatePresetHelp()
    {
        if (_presetBox.SelectedItem is PresetItem item)
        {
            var help = Presets.First(p => p.Id == item.Id).Help;
            _presetHelp.Text = help;
        }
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

        var preset = _presetBox.SelectedItem is PresetItem pi ? pi.Id : "balanced";
        _settings.StreamingQualityPreset = preset;
        _settings.PlaybackDelayMs = delay;
        _settings.Save();

        if (_streamingActive)
        {
            MessageBox.Show(
                "Settings saved. Stop streaming and start again for the new quality and delay to take effect.",
                "win2ap",
                MessageBoxButtons.OK,
                MessageBoxIcon.Information);
        }

        DialogResult = DialogResult.OK;
        Close();
    }

    private sealed class PresetItem(string id, string title)
    {
        public string Id { get; } = id;
        public override string ToString() => title;
    }
}