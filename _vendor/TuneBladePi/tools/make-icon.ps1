# Generates the TuneBladePi app icon (multi-size PNG-payload .ico).
# Design: teal->blue gradient disc with three white "equalizer" bars.
Add-Type -AssemblyName System.Drawing

function New-IconPng([int]$size) {
    $bmp = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.Clear([System.Drawing.Color]::Transparent)

    # Gradient disc (slight inset so the antialiased edge isn't clipped).
    $inset = [Math]::Max(1, [int]($size * 0.04))
    $rect = New-Object System.Drawing.Rectangle($inset, $inset, ($size - 2*$inset), ($size - 2*$inset))
    $c1 = [System.Drawing.Color]::FromArgb(255, 34, 211, 198)   # teal  #22D3C6
    $c2 = [System.Drawing.Color]::FromArgb(255, 37, 99, 235)    # blue  #2563EB
    $brush = New-Object System.Drawing.Drawing2D.LinearGradientBrush($rect, $c1, $c2, 70)
    $g.FillEllipse($brush, $rect)

    # Three rounded "equalizer" bars (heights 0.34, 0.54, 0.42 of the disc).
    $white = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 255, 255, 255))
    $barW = [double]$size * 0.13
    $gap  = [double]$size * 0.075
    $totalW = 3*$barW + 2*$gap
    $startX = ([double]$size - $totalW) / 2.0
    $cy = [double]$size * 0.5
    $heights = @(0.34, 0.56, 0.44)
    for ($i = 0; $i -lt 3; $i++) {
        $h = [double]$size * $heights[$i]
        $x = $startX + $i * ($barW + $gap)
        $y = $cy - $h/2.0
        $r = $barW / 2.0
        $path = New-Object System.Drawing.Drawing2D.GraphicsPath
        $d = 2.0*$r
        $path.AddArc($x, $y, $d, $d, 180, 180)
        $path.AddArc($x, ($y + $h - $d), $d, $d, 0, 180)
        $path.CloseFigure()
        $g.FillPath($white, $path)
        $path.Dispose()
    }

    $g.Dispose()
    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    return ,$ms.ToArray()
}

$sizes = @(16, 24, 32, 48, 64, 128, 256)
$pngs = @{}
foreach ($s in $sizes) { $pngs[$s] = New-IconPng $s }

$out = New-Object System.IO.MemoryStream
$bw = New-Object System.IO.BinaryWriter($out)
# ICONDIR
$bw.Write([UInt16]0); $bw.Write([UInt16]1); $bw.Write([UInt16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
foreach ($s in $sizes) {
    $data = $pngs[$s]
    $dim = if ($s -ge 256) { 0 } else { $s }
    $bw.Write([Byte]$dim); $bw.Write([Byte]$dim)   # width, height
    $bw.Write([Byte]0); $bw.Write([Byte]0)         # palette, reserved
    $bw.Write([UInt16]1); $bw.Write([UInt16]32)    # planes, bpp
    $bw.Write([UInt32]$data.Length)
    $bw.Write([UInt32]$offset)
    $offset += $data.Length
}
foreach ($s in $sizes) { $bw.Write($pngs[$s]) }
$bw.Flush()
$path = "src/TuneBladePi.App/Assets/app.ico"
[System.IO.File]::WriteAllBytes((Resolve-Path .).Path + "/" + $path, $out.ToArray())
# Also drop a 256px PNG for any non-ico needs.
[System.IO.File]::WriteAllBytes((Resolve-Path .).Path + "/src/TuneBladePi.App/Assets/app-256.png", $pngs[256])
Write-Output ("Wrote {0} ({1} bytes, {2} sizes)" -f $path, $out.ToArray().Length, $sizes.Count)
