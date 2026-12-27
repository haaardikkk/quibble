# Draws the pictures in the installer: the pencilled Q and the sphere of dots on brushed steel. Twice the size, for sharp screens.
Add-Type -AssemblyName System.Drawing
$out = Join-Path (Split-Path $PSScriptRoot) "src-tauri/installer"
function New-Art($w, $h, $back, $file, $draw) {
  $b = New-Object Drawing.Bitmap $w, $h, ([Drawing.Imaging.PixelFormat]::Format24bppRgb)
  $g = [Drawing.Graphics]::FromImage($b); $g.SmoothingMode = "AntiAlias"; $g.Clear([Drawing.ColorTranslator]::FromHtml($back))
  & $draw $g; $g.Dispose(); $b.Save((Join-Path $out $file), [Drawing.Imaging.ImageFormat]::Bmp); $b.Dispose()
}
function New-Pencil($colour, $width) {
  $p = New-Object Drawing.Pen ([Drawing.ColorTranslator]::FromHtml($colour)), $width
  $p.StartCap = $p.EndCap = "Round"; $p.LineJoin = "Round"; $p
}
# The same curves as icon.svg, placed at x, y with a scale.
function Add-Mark($g, $x, $y, $s, $colour) {
  $path = New-Object Drawing.Drawing2D.GraphicsPath
  $n = 672,262, 560,176, 330,214, 268,420, 206,640, 372,800, 548,776, 742,750, 832,566, 760,400, 706,276, 566,232, 436,268
  $pts = for ($i = 0; $i -lt $n.Count; $i += 2) { New-Object Drawing.PointF ($x + $n[$i] * $s), ($y + $n[$i + 1] * $s) }
  $path.AddBeziers([Drawing.PointF[]]$pts)
  $pen = New-Pencil $colour (84 * $s)
  $g.DrawPath($pen, $path)
  $g.DrawBezier($pen, ($x + 560 * $s), ($y + 598 * $s), ($x + 640 * $s), ($y + 660 * $s), ($x + 716 * $s), ($y + 738 * $s), ($x + 800 * $s), ($y + 822 * $s))
}
# Brushed steel: a slow fade from top to bottom with fine streaks across.
function Add-Steel($g, $w, $h, $from, $to) {
  $r = New-Object Drawing.Rectangle 0, 0, $w, $h
  $g.FillRectangle((New-Object Drawing.Drawing2D.LinearGradientBrush $r, ([Drawing.ColorTranslator]::FromHtml($from)), ([Drawing.ColorTranslator]::FromHtml($to)), 90), $r)
  $dice = New-Object Random 7
  for ($i = 0; $i -lt $h * 3; $i++) {
    $c = if ($dice.Next(2)) { 255 } else { 0 }
    $x = $dice.Next(-200, $w); $y = $dice.Next($h)
    $g.DrawLine((New-Object Drawing.Pen ([Drawing.Color]::FromArgb($dice.Next(3, 11), $c, $c, $c))), $x, $y, ($x + $dice.Next(80, 420)), $y)
  }
}
New-Art 328 628 "#33373C" "sidebar.bmp" {
  param($g)
  Add-Steel $g 328 628 "#474C52" "#24272A"
  Add-Mark $g 6 14 0.13 "#FF6243"
  # The sphere, mid-word: the bands near the middle are loud.
  $n = 620
  for ($i = 0; $i -lt $n; $i++) {
    $y = 1 - (2 * $i + 1) / $n; $r = [Math]::Sqrt(1 - $y * $y); $a = $i * 2.399963
    $x = [Math]::Cos($a) * $r; $z0 = [Math]::Sin($a) * $r
    $yy = $y * 0.93 - $z0 * 0.37; $z = $y * 0.37 + $z0 * 0.93; $near = ($z + 1) / 2
    $v = [Math]::Exp(-[Math]::Pow(([Math]::Abs($y) - 0.3) * 5, 2)) * (0.5 + 0.5 * [Math]::Sin($z * 5 + 1))
    $out = 112 * (1 + $v * 0.3); $d = 1.9 * (0.5 + $near * 0.65 + $v * 0.95)
    $b = New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb([int][Math]::Min(255, 255 * (0.14 + $near * $near * 0.6 + $v * 0.4 * $near)), 244, 246, 247))
    $g.FillEllipse($b, [single](164 + $x * $out - $d), [single](370 + $yy * $out - $d), [single]($d * 2), [single]($d * 2))
  }
}
New-Art 300 114 "#D3D7DA" "header.bmp" { param($g) Add-Mark $g 20 2 0.105 "#AD240D" }
