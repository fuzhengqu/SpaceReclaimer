# 生成 SpaceReclaimer 应用图标 (app.ico)：128x128、64/48/32/16 多尺寸，深蓝底 + 白色回收箭头。
Add-Type -AssemblyName System.Drawing

function New-IconBitmap([int]$size) {
    $bmp = New-Object System.Drawing.Bitmap($size, $size)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    # 背景（深蓝渐变）
    $rect = New-Object System.Drawing.Rectangle(0, 0, $size, $size)
    $c1 = [System.Drawing.Color]::FromArgb(255, 21, 58, 122)
    $c2 = [System.Drawing.Color]::FromArgb(255, 42, 110, 200)
    $br = New-Object System.Drawing.Drawing2D.LinearGradientBrush($rect, $c1, $c2, 45.0)
    $g.FillRectangle($br, $rect)
    $br.Dispose()
    # 白色循环箭头（简化为三段弧 + 三角）
    $penW = [Math]::Max(2.0, $size / 12.0)
    $pen = New-Object System.Drawing.Pen([System.Drawing.Color]::White, $penW)
    $pen.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $pen.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $m = $size * 0.24
    $g.DrawArc($pen, $m, $m, $size - 2 * $m, $size - 2 * $m, 110, 300)
    $pen.Dispose()
    # 箭头三角
    $s = $size * 0.16
    $pts = @(
        (New-Object System.Drawing.PointF([float]($size * 0.50), [float]($m - $s * 0.45))),
        (New-Object System.Drawing.PointF([float]($size * 0.50 + $s * 0.7), [float]($m + $s * 0.35))),
        (New-Object System.Drawing.PointF([float]($size * 0.50 - $s * 0.7), [float]($m + $s * 0.35)))
    )
    $g.FillPolygon([System.Drawing.Brushes]::White, $pts)
    $g.Dispose()
    return $bmp
}

$outDir = "D:\AI\vibecoding\SpaceReclaimer\src\App\Assets"
New-Item -ItemType Directory -Force -Path $outDir | Out-Null
$icoPath = Join-Path $outDir "app.ico"

$sizes = @(16, 32, 48, 64, 128, 256)
$images = @()
foreach ($sz in $sizes) {
    $bmp = New-IconBitmap $sz
    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    $images += , @($sz, $ms.ToArray())
    $bmp.Dispose()
}

# 手动组装 ICO（PNG 压缩存储，Vista+ 支持）
$fs = [System.IO.File]::Create($icoPath)
$bw = New-Object System.IO.BinaryWriter($fs)
$bw.Write([UInt16]0)          # reserved
$bw.Write([UInt16]1)          # type = icon
$bw.Write([UInt16]$images.Count)
$offset = 6 + 16 * $images.Count
foreach ($img in $images) {
    $sz = [int]$img[0]
    $data = [byte[]]$img[1]
    $bw.Write([byte]($(if ($sz -ge 256) { 0 } else { $sz })))  # width
    $bw.Write([byte]($(if ($sz -ge 256) { 0 } else { $sz })))  # height
    $bw.Write([byte]0)         # color count
    $bw.Write([byte]0)         # reserved
    $bw.Write([UInt16]1)       # planes
    $bw.Write([UInt16]32)      # bit count
    $bw.Write([UInt32]$data.Length)
    $bw.Write([UInt32]$offset)
    $offset += $data.Length
}
foreach ($img in $images) { $bw.Write([byte[]]$img[1]) }
$bw.Flush(); $bw.Close(); $fs.Close()
Write-Host "已生成图标: $icoPath"
