Add-Type -AssemblyName System.Drawing

$root = Split-Path -Parent $PSScriptRoot
$iconDir = Join-Path $root "icons"
New-Item -ItemType Directory -Force $iconDir | Out-Null

function New-LogoBitmap([int]$px) {
    $bmp = [System.Drawing.Bitmap]::new($px, $px)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)

    [single]$pad = [Math]::Max(1.0, $px * 0.02)
    [single]$w = $px - 2 * $pad
    $rect = [System.Drawing.RectangleF]::new($pad, $pad, $w, $w)
    [single]$radius = $px * 0.225
    [single]$d = $radius * 2
    $path = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $path.AddArc($rect.X, $rect.Y, $d, $d, 180, 90)
    $path.AddArc($rect.Right - $d, $rect.Y, $d, $d, 270, 90)
    $path.AddArc($rect.Right - $d, $rect.Bottom - $d, $d, $d, 0, 90)
    $path.AddArc($rect.X, $rect.Bottom - $d, $d, $d, 90, 90)
    $path.CloseFigure()

    $c1 = [System.Drawing.Color]::FromArgb(255, 79, 70, 229)
    $c2 = [System.Drawing.Color]::FromArgb(255, 124, 58, 237)
    $brush = [System.Drawing.Drawing2D.LinearGradientBrush]::new($rect, $c1, $c2, 45.0)
    $g.FillPath($brush, $path)
    $brush.Dispose()

    $gloss = [System.Drawing.Drawing2D.LinearGradientBrush]::new(
        $rect,
        [System.Drawing.Color]::FromArgb(46, 255, 255, 255),
        [System.Drawing.Color]::FromArgb(0, 255, 255, 255),
        90.0)
    $g.FillPath($gloss, $path)
    $gloss.Dispose()

    [single]$cx = $px * 0.5
    [single]$cy = $px * 0.52
    [single]$r = $px * 0.245
    $pts = @(
        [System.Drawing.PointF]::new($cx, $cy - $r),
        [System.Drawing.PointF]::new($cx + $r * 0.72, $cy),
        [System.Drawing.PointF]::new($cx, $cy + $r),
        [System.Drawing.PointF]::new($cx - $r * 0.72, $cy)
    )
    $diamond = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $diamond.AddPolygon($pts)
    $white = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::White)
    $g.FillPath($white, $diamond)
    $diamond.Dispose()

    [single]$dot = $px * 0.105
    $g.FillEllipse($white, [single]($px * 0.705), [single]($px * 0.215), $dot, $dot)
    $white.Dispose()
    $path.Dispose()
    $g.Dispose()
    return $bmp
}

$sizes = @(16, 24, 32, 48, 64, 128, 256, 512)
$png = @{}
foreach ($s in $sizes) {
    $bmp = New-LogoBitmap $s
    $p = Join-Path $iconDir "logo-$s.png"
    $bmp.Save($p, [System.Drawing.Imaging.ImageFormat]::Png)
    $png[$s] = [System.IO.File]::ReadAllBytes($p)
    $bmp.Dispose()
}

Copy-Item (Join-Path $iconDir "logo-32.png") (Join-Path $iconDir "32x32.png") -Force
Copy-Item (Join-Path $iconDir "logo-128.png") (Join-Path $iconDir "128x128.png") -Force
Copy-Item (Join-Path $iconDir "logo-256.png") (Join-Path $iconDir "128x128@2x.png") -Force
Copy-Item (Join-Path $iconDir "logo-512.png") (Join-Path $iconDir "icon.png") -Force

$icoSizes = @(16, 24, 32, 48, 64, 128, 256)
$header = [System.IO.MemoryStream]::new()
$bw = [System.IO.BinaryWriter]::new($header)
$bw.Write([UInt16]0)
$bw.Write([UInt16]1)
$bw.Write([UInt16]$icoSizes.Count)
$offset = 6 + 16 * $icoSizes.Count
$entries = [System.IO.MemoryStream]::new()
$body = [System.IO.MemoryStream]::new()
foreach ($s in $icoSizes) {
    $data = $png[$s]
    $eb = [System.IO.BinaryWriter]::new($entries)
    if ($s -ge 256) { $dim = 0 } else { $dim = $s }
    $eb.Write([byte]$dim)
    $eb.Write([byte]$dim)
    $eb.Write([byte]0)
    $eb.Write([byte]0)
    $eb.Write([UInt16]1)
    $eb.Write([UInt16]32)
    $eb.Write([UInt32]$data.Length)
    $eb.Write([UInt32]$offset)
    $eb.Flush()
    $offset = $offset + $data.Length
    $body.Write($data, 0, $data.Length)
}
$ico = [System.IO.MemoryStream]::new()
$ico.Write($header.ToArray(), 0, $header.Length)
$ico.Write($entries.ToArray(), 0, $entries.Length)
$ico.Write($body.ToArray(), 0, $body.Length)
[System.IO.File]::WriteAllBytes((Join-Path $iconDir "icon.ico"), $ico.ToArray())
$bw.Dispose(); $header.Dispose(); $entries.Dispose(); $body.Dispose(); $ico.Dispose()
Write-Output ("icon.ico {0} bytes" -f (Get-Item (Join-Path $iconDir 'icon.ico')).Length)
Get-ChildItem $iconDir | Select-Object Name, Length
