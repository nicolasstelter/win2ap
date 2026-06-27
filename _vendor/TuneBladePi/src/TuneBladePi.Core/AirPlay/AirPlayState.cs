namespace TuneBladePi.Core.AirPlay;

/// <summary>Lifecycle of an <see cref="AirPlaySession"/>, surfaced to the UI.</summary>
public enum AirPlayState
{
    Disconnected,
    Connecting,
    Streaming,
    Error,
}

/// <summary>Raised whenever the session state changes (with an optional message).</summary>
public sealed class AirPlayStateEventArgs(AirPlayState state, string? message = null) : EventArgs
{
    public AirPlayState State { get; } = state;
    public string? Message { get; } = message;
}
