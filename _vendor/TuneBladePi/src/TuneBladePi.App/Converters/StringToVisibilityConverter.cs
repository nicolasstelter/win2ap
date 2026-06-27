using System.Globalization;
using System.Windows;
using System.Windows.Data;

namespace TuneBladePi.App.Converters;

/// <summary>
/// Shows an element only when the bound string is non-empty. Used for the
/// "now playing source" badge, which should disappear when no source is known.
/// </summary>
public sealed class StringToVisibilityConverter : IValueConverter
{
    public object Convert(object? value, Type targetType, object? parameter, CultureInfo culture)
        => string.IsNullOrWhiteSpace(value as string) ? Visibility.Collapsed : Visibility.Visible;

    public object ConvertBack(object? value, Type targetType, object? parameter, CultureInfo culture)
        => throw new NotSupportedException();
}
