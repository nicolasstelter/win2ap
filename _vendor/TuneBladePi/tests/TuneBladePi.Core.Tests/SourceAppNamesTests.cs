using TuneBladePi.Core.Metadata;
using Xunit;

namespace TuneBladePi.Core.Tests;

public class SourceAppNamesTests
{
    [Theory]
    [InlineData("Spotify.exe", "Spotify")]
    [InlineData("chrome.exe", "Chrome")]
    [InlineData("msedge.exe", "Edge")]
    [InlineData("firefox.exe", "Firefox")]
    [InlineData("vlc.exe", "VLC")]
    [InlineData("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic", "Media Player")]
    public void Friendly_MapsKnownApps(string appId, string expected)
        => Assert.Equal(expected, SourceAppNames.Friendly(appId));

    [Theory]
    [InlineData(null, "")]
    [InlineData("", "")]
    [InlineData("   ", "")]
    public void Friendly_EmptyInput_ReturnsEmpty(string? appId, string expected)
        => Assert.Equal(expected, SourceAppNames.Friendly(appId));

    [Fact]
    public void Friendly_UnknownAumid_StripsEntryPointSuffix()
        => Assert.Equal("Contoso.Player_abc123", SourceAppNames.Friendly("Contoso.Player_abc123!App"));

    [Fact]
    public void Friendly_UnknownWithoutBang_ReturnedVerbatim()
        => Assert.Equal("SomeRandomApp", SourceAppNames.Friendly("SomeRandomApp"));
}
