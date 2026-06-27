namespace TuneBladePi.Core.Common;

/// <summary>
/// Helpers for fire-and-forget tasks. A bare <c>_ = SomethingAsync();</c> silently
/// swallows whatever the task faults with — and for a <see cref="Task"/> it can later
/// escalate through <c>TaskScheduler.UnobservedTaskException</c>. <see cref="SafeFireAndForget"/>
/// observes the task on a detached continuation and routes any fault to a callback
/// (typically a logger) instead, so background work can never crash the app unseen.
/// </summary>
public static class TaskExtensions
{
    /// <summary>
    /// Run a task without awaiting it, but observe the result so a fault is reported
    /// to <paramref name="onError"/> rather than lost.
    /// </summary>
    public static void SafeFireAndForget(this Task task, Action<Exception>? onError = null)
    {
        ArgumentNullException.ThrowIfNull(task);
        _ = Awaited(task, onError);

        static async Task Awaited(Task t, Action<Exception>? handler)
        {
            try { await t.ConfigureAwait(false); }
            catch (Exception ex) { handler?.Invoke(ex); }
        }
    }
}
