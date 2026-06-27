using TuneBladePi.Core.Common;
using Xunit;

namespace TuneBladePi.Core.Tests;

public class LogClassifierTests
{
    [Theory]
    [InlineData("Connection failed")]
    [InlineData("Unhandled exception in pump")]
    [InlineData("Could not open capture device")]
    [InlineData("Hôte introuvable")]
    [InlineData("Le receiver est injoignable")]
    [InlineData("Délai dépassé")]
    public void Classify_ErrorKeywords(string message)
        => Assert.Equal(LogLevel.Error, LogClassifier.Classify(message));

    [Theory]
    [InlineData("firewall may be blocking")]
    [InlineData("Pare-feu suspecté")]
    [InlineData("Reconnecting in 2s")]
    [InlineData("Nouvelle tentative de connexion")]
    [InlineData("buffer starve detected")]
    public void Classify_WarningKeywords(string message)
        => Assert.Equal(LogLevel.Warning, LogClassifier.Classify(message));

    [Theory]
    [InlineData("Streaming started")]
    [InlineData("Now playing: track")]
    [InlineData("")]
    public void Classify_DefaultsToInfo(string message)
        => Assert.Equal(LogLevel.Info, LogClassifier.Classify(message));

    [Fact]
    public void Classify_ErrorTakesPrecedenceOverWarning()
    {
        // Contains both "reconnect" (warning) and "fail" (error): error wins.
        Assert.Equal(LogLevel.Error, LogClassifier.Classify("reconnect failed"));
    }
}
