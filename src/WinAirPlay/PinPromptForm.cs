namespace WinAirPlay;

internal sealed class PinPromptForm : Form
{
    private readonly TextBox _pinBox;
    private readonly Button _ok;
    private readonly Button _cancel;

    public string PinCode => _pinBox.Text.Trim();

    public PinPromptForm(string receiverName)
    {
        Text = "WinAirPlay — Pair with Apple TV";
        FormBorderStyle = FormBorderStyle.FixedDialog;
        MaximizeBox = false;
        MinimizeBox = false;
        StartPosition = FormStartPosition.CenterScreen;
        ClientSize = new Size(360, 170);
        ShowInTaskbar = true;
        TopMost = true;

        var label = new Label
        {
            AutoSize = false,
            Location = new Point(16, 16),
            Size = new Size(328, 48),
            Text = $"A 4-digit code should appear on “{receiverName}”.\nEnter it below:",
        };

        _pinBox = new TextBox
        {
            Location = new Point(16, 72),
            Size = new Size(328, 27),
            MaxLength = 4,
            Font = new Font(Font.FontFamily, 14F),
            TextAlign = HorizontalAlignment.Center,
        };

        _ok = new Button
        {
            Text = "Connect",
            DialogResult = DialogResult.OK,
            Location = new Point(168, 118),
            Size = new Size(88, 32),
        };
        _cancel = new Button
        {
            Text = "Cancel",
            DialogResult = DialogResult.Cancel,
            Location = new Point(264, 118),
            Size = new Size(80, 32),
        };

        AcceptButton = _ok;
        CancelButton = _cancel;
        Controls.AddRange([label, _pinBox, _ok, _cancel]);
    }

    protected override void OnShown(EventArgs e)
    {
        base.OnShown(e);
        _pinBox.Focus();
    }
}
