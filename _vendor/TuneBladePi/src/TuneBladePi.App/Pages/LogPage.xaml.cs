using System.Collections.Specialized;
using System.Windows;
using System.Windows.Controls;

namespace TuneBladePi.App.Pages;

/// <summary>
/// "Journal" — the activity log with its severity filter and copy/clear/save actions.
/// While this page is shown it keeps the list pinned to the newest line; it stops
/// listening when navigated away so there's no work (or leak) in the background.
/// </summary>
public partial class LogPage : Page
{
    public LogPage()
    {
        InitializeComponent();
        DataContext = App.ViewModel;
        Loaded += OnLoaded;
        Unloaded += OnUnloaded;
    }

    private void OnLoaded(object sender, RoutedEventArgs e)
    {
        App.ViewModel.LogLines.CollectionChanged += OnLogLinesChanged;
        ScrollToNewest();   // catch up to anything logged while we were off-screen
    }

    private void OnUnloaded(object sender, RoutedEventArgs e) =>
        App.ViewModel.LogLines.CollectionChanged -= OnLogLinesChanged;

    private void OnLogLinesChanged(object? sender, NotifyCollectionChangedEventArgs e)
    {
        if (e.Action == NotifyCollectionChangedAction.Add) ScrollToNewest();
    }

    /// <summary>
    /// Scroll to the last item of the filtered view (<c>Items</c>, not the source
    /// collection) so it works even when a severity filter is hiding the newest entry.
    /// </summary>
    private void ScrollToNewest()
    {
        int count = LogListView.Items.Count;
        if (count == 0) return;
        var last = LogListView.Items[count - 1];
        if (last is not null) LogListView.ScrollIntoView(last);
    }
}
