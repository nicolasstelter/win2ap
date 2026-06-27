using System.Globalization;
using System.Windows;
using System.Windows.Media;

namespace TuneBladePi.App.Controls;

/// <summary>
/// A premium stereo VU meter (§7.3): two horizontal bars (L / R) filled with a fixed
/// green → yellow → red gradient that is <em>revealed</em> by the live level (so the
/// colours never shift as the bar moves), a slowly-falling white peak-hold marker per
/// channel, and faint dB graduation ticks (0 / −3 / −6 / −12 / −20 dB). Drawn directly
/// in <see cref="OnRender"/> for crisp, theme-agnostic visuals with no per-frame
/// allocations beyond the text. Levels are linear 0..1 (see
/// <c>RtpAudioSender.ComputePeaks</c> / <c>VuMeter.Hold</c>).
/// </summary>
public sealed class StereoVuMeter : FrameworkElement
{
    // Fixed gradient: mostly green, yellow near the top, red at the very top.
    private static readonly Brush GradientBrush = CreateGradient();
    private static readonly Brush TrackBrush = Frozen(Color.FromArgb(0x33, 0x88, 0x88, 0x88));
    private static readonly Brush PeakBrush = Frozen(Color.FromArgb(0xE6, 0xFF, 0xFF, 0xFF));
    private static readonly Brush TickBrush = Frozen(Color.FromArgb(0x40, 0x88, 0x88, 0x88));
    private static readonly Brush TextBrush = Frozen(Color.FromArgb(0x99, 0x88, 0x88, 0x88));
    private static readonly Pen TickPen = FrozenPen(TickBrush, 1);
    private static readonly Typeface LabelFace = new("Segoe UI");

    // dB graduations and their linear position (10^(dB/20)).
    private static readonly (string Label, double Frac)[] Graduations =
    [
        ("0", 1.0), ("-3", 0.7079), ("-6", 0.5012), ("-12", 0.2512), ("-20", 0.1),
    ];

    public static readonly DependencyProperty LeftLevelProperty = Level(nameof(LeftLevel));
    public static readonly DependencyProperty RightLevelProperty = Level(nameof(RightLevel));
    public static readonly DependencyProperty LeftPeakProperty = Level(nameof(LeftPeak));
    public static readonly DependencyProperty RightPeakProperty = Level(nameof(RightPeak));

    public double LeftLevel { get => (double)GetValue(LeftLevelProperty); set => SetValue(LeftLevelProperty, value); }
    public double RightLevel { get => (double)GetValue(RightLevelProperty); set => SetValue(RightLevelProperty, value); }
    public double LeftPeak { get => (double)GetValue(LeftPeakProperty); set => SetValue(LeftPeakProperty, value); }
    public double RightPeak { get => (double)GetValue(RightPeakProperty); set => SetValue(RightPeakProperty, value); }

    private static DependencyProperty Level(string name) => DependencyProperty.Register(
        name, typeof(double), typeof(StereoVuMeter),
        new FrameworkPropertyMetadata(0.0, FrameworkPropertyMetadataOptions.AffectsRender));

    protected override void OnRender(DrawingContext dc)
    {
        double w = ActualWidth, h = ActualHeight;
        if (w <= 0 || h <= 0) return;

        double dpi = VisualTreeHelper.GetDpi(this).PixelsPerDip;
        const double gutter = 16, rightPad = 6, scaleH = 14, gap = 6;
        double barX = gutter;
        double barW = Math.Max(0, w - barX - rightPad);
        double barsH = Math.Max(0, h - scaleH);
        double barH = Math.Max(4, (barsH - gap) / 2);
        double y1 = 0, y2 = barH + gap;
        double rad = Math.Min(3, barH / 2);

        // Graduation ticks behind the bars + dB labels in the bottom strip.
        double barsBottom = y2 + barH;
        foreach (var (label, frac) in Graduations)
        {
            double x = barX + frac * barW;
            dc.DrawLine(TickPen, new Point(x, y1), new Point(x, barsBottom));
            var ft = Text(label, dpi);
            dc.DrawText(ft, new Point(Math.Clamp(x - ft.Width / 2, barX, barX + barW - ft.Width), barsBottom));
        }

        DrawBar(dc, barX, y1, barW, barH, rad, LeftLevel, LeftPeak, "L", dpi);
        DrawBar(dc, barX, y2, barW, barH, rad, RightLevel, RightPeak, "R", dpi);
    }

    private static void DrawBar(
        DrawingContext dc, double x, double y, double w, double h, double rad,
        double level, double peak, string channel, double dpi)
    {
        var full = new Rect(x, y, w, h);
        dc.PushClip(new RectangleGeometry(full, rad, rad));

        dc.DrawRectangle(TrackBrush, null, full);                       // dark track
        double fillW = Math.Clamp(level, 0, 1) * w;
        if (fillW > 0)
        {
            dc.PushClip(new RectangleGeometry(new Rect(x, y, fillW, h)));
            dc.DrawRectangle(GradientBrush, null, full);                // gradient revealed by level
            dc.Pop();
        }

        double p = Math.Clamp(peak, 0, 1);
        if (p > 0)
        {
            double px = x + p * w;
            dc.DrawRectangle(PeakBrush, null, new Rect(px - 1, y, 2, h)); // peak-hold marker
        }
        dc.Pop();

        // Channel label ("L"/"R") in the left gutter, vertically centred on the bar.
        var ft = new FormattedText(channel, CultureInfo.InvariantCulture, FlowDirection.LeftToRight,
            LabelFace, 10, TextBrush, dpi);
        dc.DrawText(ft, new Point(2, y + (h - ft.Height) / 2));
    }

    private static FormattedText Text(string s, double dpi) =>
        new(s, CultureInfo.InvariantCulture, FlowDirection.LeftToRight, LabelFace, 9, TextBrush, dpi);

    private static LinearGradientBrush CreateGradient()
    {
        var brush = new LinearGradientBrush
        {
            StartPoint = new Point(0, 0),
            EndPoint = new Point(1, 0),
            GradientStops =
            [
                new GradientStop(Color.FromRgb(0x16, 0xA3, 0x4A), 0.00),
                new GradientStop(Color.FromRgb(0x22, 0xC5, 0x5E), 0.55),
                new GradientStop(Color.FromRgb(0xEA, 0xB3, 0x08), 0.80),
                new GradientStop(Color.FromRgb(0xF5, 0x9E, 0x0B), 0.92),
                new GradientStop(Color.FromRgb(0xEF, 0x44, 0x44), 1.00),
            ],
        };
        brush.Freeze();
        return brush;
    }

    private static Brush Frozen(Color c)
    {
        var b = new SolidColorBrush(c);
        b.Freeze();
        return b;
    }

    private static Pen FrozenPen(Brush b, double thickness)
    {
        var p = new Pen(b, thickness);
        p.Freeze();
        return p;
    }
}
