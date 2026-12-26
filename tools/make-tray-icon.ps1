# Generates win2ap tray icons (multi-size PNG-payload .ico).
# Design: colored rounded tile; sound-wave bars + transmitter arcs from the last peak.
# Idle: deep blue -> cyan. Streaming: teal -> emerald. Same glyph at every size.
param(
    [string]$OutDir = "src/WinAirPlay/Assets"
)

Add-Type -AssemblyName System.Drawing

function Draw-RoundedRect(
    [System.Drawing.Graphics]$g,
    [System.Drawing.Brush]$brush,
    [double]$x, [double]$y, [double]$w, [double]$h, [double]$r
) {
    $r = [Math]::Min($r, [Math]::Min($w, $h) / 2.0)
    $d = 2.0 * $r
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $path.AddArc($x, $y, $d, $d, 180, 90)
    $path.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
    $path.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
    $path.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
    $path.CloseFigure()
    $g.FillPath($brush, $path)
    $path.Dispose()
}

function Draw-Glyph([System.Drawing.Graphics]$g, [int]$size, [bool]$streaming) {
    $inset = [Math]::Max(1, [int]($size * 0.0625))
    $rect = New-Object System.Drawing.Rectangle($inset, $inset, ($size - 2 * $inset), ($size - 2 * $inset))
    $radius = [Math]::Max(2, [int]($size * 0.1875))

    if ($streaming) {
        $c1 = [System.Drawing.Color]::FromArgb(255, 15, 118, 110)   # teal    #0F766E
        $c2 = [System.Drawing.Color]::FromArgb(255, 52, 211, 153)   # emerald #34D399
    } else {
        $c1 = [System.Drawing.Color]::FromArgb(255, 11, 79, 138)    # blue    #0B4F8A
        $c2 = [System.Drawing.Color]::FromArgb(255, 34, 211, 238)   # cyan    #22D3EE
    }
    $brush = New-Object System.Drawing.Drawing2D.LinearGradientBrush($rect, $c1, $c2, 45)
    Draw-RoundedRect $g $brush $rect.X $rect.Y $rect.Width $rect.Height $radius
    $brush.Dispose()

    $white = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 255, 255, 255))
    $small = $size -lt 24

    if ($small) {
        # Same two-wave mark, simplified: 3 thicker bars + 2 arcs, wider gaps.
        $barW = [Math]::Max(2.0, $size * 0.12)
        $gap = [Math]::Max(1.5, $size * 0.075)
        $heights = @(0.20, 0.32, 0.46)
        $barCount = 3
        $arcRadii = @(0.12, 0.22)
        $stroke = [Math]::Max(1.6, $size * 0.095)
        $startX = $size * 0.15
        $baseline = $size * 0.76
    } else {
        $barW = [Math]::Max(2.0, $size * 0.0742)
        $gap = [Math]::Max(1.5, $size * 0.0430)
        $heights = @(0.1328, 0.2461, 0.1836, 0.3594)
        $barCount = 4
        $arcRadii = @(0.0625, 0.125, 0.1875)
        $stroke = [Math]::Max(1.8, $size * 0.0508)
        $startX = $size * 0.1953
        $baseline = $size * 0.7266
    }

    $lastTop = 0.0
    $originX = 0.0
    for ($i = 0; $i -lt $barCount; $i++) {
        $h = [double]$size * $heights[$i]
        $x = $startX + $i * ($barW + $gap)
        $y = $baseline - $h
        Draw-RoundedRect $g $white $x $y $barW $h ($barW / 2.0)
        if ($i -eq ($barCount - 1)) {
            $originX = $x + $barW / 2.0
            $lastTop = $y
        }
    }
    $white.Dispose()

    $pen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(255, 255, 255, 255), $stroke)
    $pen.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $pen.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    foreach ($rf in $arcRadii) {
        $r = [double]$size * $rf
        # Quarter-circle from 12 o'clock to 3 o'clock, rising from the last bar peak.
        $g.DrawArc($pen, ($originX - $r), ($lastTop - $r), (2.0 * $r), (2.0 * $r), 270, 90)
    }
    $pen.Dispose()
}

function New-IconPng([int]$size, [bool]$streaming) {
    $bmp = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)
    Draw-Glyph $g $size $streaming
    $g.Dispose()
    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    return ,$ms.ToArray()
}

function Write-Ico([string]$path, [bool]$streaming) {
    $sizes = @(16, 24, 32, 48, 64, 128, 256)
    $pngs = @{}
    foreach ($s in $sizes) { $pngs[$s] = New-IconPng $s $streaming }

    $out = New-Object System.IO.MemoryStream
    $bw = New-Object System.IO.BinaryWriter($out)
    $bw.Write([UInt16]0); $bw.Write([UInt16]1); $bw.Write([UInt16]$sizes.Count)
    $offset = 6 + 16 * $sizes.Count
    foreach ($s in $sizes) {
        $data = $pngs[$s]
        $dim = if ($s -ge 256) { 0 } else { $s }
        $bw.Write([Byte]$dim); $bw.Write([Byte]$dim)
        $bw.Write([Byte]0); $bw.Write([Byte]0)
        $bw.Write([UInt16]1); $bw.Write([UInt16]32)
        $bw.Write([UInt32]$data.Length)
        $bw.Write([UInt32]$offset)
        $offset += $data.Length
    }
    foreach ($s in $sizes) { $bw.Write($pngs[$s]) }
    $bw.Flush()
    $dir = Split-Path $path -Parent
    if ($dir -and -not (Test-Path $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
    [System.IO.File]::WriteAllBytes($path, $out.ToArray())
    Write-Output ("Wrote {0} ({1} bytes)" -f $path, $out.ToArray().Length)
}

$root = Split-Path $PSScriptRoot -Parent
$assets = Join-Path $root $OutDir
Write-Ico (Join-Path $assets "tray.ico") $false
Write-Ico (Join-Path $assets "tray-streaming.ico") $true
[System.IO.File]::WriteAllBytes((Join-Path $assets "tray-256.png"), (New-IconPng 256 $false))
Write-Output "Wrote tray-256.png"
