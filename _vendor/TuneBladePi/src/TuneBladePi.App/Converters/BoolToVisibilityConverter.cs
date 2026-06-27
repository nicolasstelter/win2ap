using System.Globalization;
using System.Windows;
using System.Windows.Data;

namespace TuneBladePi.App.Converters;

/// <summary>
/// Boolean → <see cref="Visibility"/> converter that, unlike the built-in
/// <see cref="System.Windows.Controls.BooleanToVisibilityConverter"/>, honours a
/// <c>ConverterParameter</c> of <c>"invert"</c> to flip the result. Used all over
/// the window for show/hide placeholders.
/// </summary>
public sealed class BoolToVisibilityConverter : IValueConverter
{
    public object Convert(object? value, Type targetType, object? parameter, CultureInfo culture)
    {
        bool flag = value is bool b && b;
        if (IsInvert(parameter)) flag = !flag;
        return flag ? Visibility.Visible : Visibility.Collapsed;
    }

    public object Convert(object? value, Type targetType, object? parameter, string? language)
        => Convert(value, targetType, parameter, CultureInfo.InvariantCulture);

    public object ConvertBack(object? value, Type targetType, object? parameter, CultureInfo culture)
    {
        bool visible = value is Visibility v && v == Visibility.Visible;
        if (IsInvert(parameter)) visible = !visible;
        return visible;
    }

    private static bool IsInvert(object? parameter) =>
        parameter is string s && s.Equals("invert", StringComparison.OrdinalIgnoreCase);
}
