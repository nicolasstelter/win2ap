namespace TuneBladePi.App.ViewModels;

/// <summary>
/// A selectable UI-theme choice for the appearance picker: a canonical
/// <see cref="Key"/> ("Dark"/"Light"/"System", persisted in settings) and a
/// localized <see cref="Label"/> shown in the combo.
/// </summary>
public sealed record ThemeOption(string Key, string Label);
