namespace WinAirPlay;

/// <summary>
/// Optional taskbar presence for the tray app (no main window UI — icon + status line only).
/// </summary>
internal sealed class TrayTaskbarForm : Form
{
    private readonly Label _status;

    /// <summary>User closed the taskbar window; preference should turn off until re-enabled in Settings.</summary>
    public event Action? TaskbarDismissed;

    public TrayTaskbarForm()
    {
        Text = "win2ap";
        ShowIcon = true;
        Icon = TrayIcons.Idle;
        FormBorderStyle = FormBorderStyle.FixedDialog;
        MaximizeBox = false;
        MinimizeBox = true;
        ControlBox = true;
        StartPosition = FormStartPosition.CenterScreen;
        ClientSize = new Size(360, 72);
        MinimumSize = Size;

        _status = new Label
        {
            AutoSize = false,
            Dock = DockStyle.Fill,
            TextAlign = ContentAlignment.MiddleCenter,
            Text = "win2ap — idle",
        };
        Controls.Add(_status);

        FormClosing += OnFormClosing;
    }

    public void ApplyVisibility(bool showInTaskbar)
    {
        if (showInTaskbar)
        {
            ShowInTaskbar = true;
            if (!Visible)
                Show();
            WindowState = FormWindowState.Minimized;
            return;
        }

        ShowInTaskbar = false;
        if (Visible)
            Hide();
    }

    public bool IsPresenceEnabled => ShowInTaskbar && Visible;

    public void SetStatusLine(string text) => _status.Text = text;

    public void SetTrayIcon(Icon icon)
    {
        Icon = icon;
    }

    private void OnFormClosing(object? sender, FormClosingEventArgs e)
    {
        if (e.CloseReason == CloseReason.UserClosing)
        {
            e.Cancel = true;
            ShowInTaskbar = false;
            Hide();
            TaskbarDismissed?.Invoke();
        }
    }
}