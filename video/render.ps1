# Draws the website's feature animation (website\demo.mp4 and demo.jpg). Needs ffmpeg on PATH.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$site = Join-Path (Split-Path $PSScriptRoot) 'website'
# 1280x720 drawing space, cropped to the editor window and its caption
$fps = 60; $W = 1280; $H = 720; $seconds = 20; $cropW = 1152; $cropH = 656

function rgb($r, $g, $b, $a = 255) { [Drawing.Color]::FromArgb([int]$a, [int]$r, [int]$g, [int]$b) }
# editor background, panel, text, accent: copied from src\settings.rs
$themes = @(
    @('Panda', @(30,31,32), @(16,16,17), @(236,236,230), @(142,196,90)),
    @('Bamboo Forest', @(24,40,30), @(15,28,21), @(222,236,214), @(176,212,92)),
    @('Sakura', @(42,31,40), @(30,21,29), @(244,228,236), @(240,140,180)),
    @('Ocean', @(19,30,50), @(11,19,34), @(214,228,244), @(80,180,240)),
    @('Dracula', @(40,42,54), @(33,34,44), @(248,248,242), @(189,147,249)),
    @('Panda', @(30,31,32), @(16,16,17), @(236,236,230), @(142,196,90))
)

$fonts = @{}
function font($size, $style = 'Regular', $family = 'Consolas') {
    $k = "$family $size $style"
    if (-not $fonts[$k]) { $fonts[$k] = New-Object Drawing.Font($family, [single]$size, [Drawing.FontStyle]$style, [Drawing.GraphicsUnit]::Pixel) }
    $fonts[$k]
}
$fmt = [Drawing.StringFormat]::GenericTypographic.Clone()
$fmt.FormatFlags = $fmt.FormatFlags -bor [Drawing.StringFormatFlags]::MeasureTrailingSpaces

# draws text and returns the x where it ends
function text($s, $x, $y, $color, $f) {
    if ($s.Length -eq 0) { return $x }
    $b = New-Object Drawing.SolidBrush($color)
    $g.DrawString($s, $f, $b, [single]$x, [single]$y, $fmt); $b.Dispose()
    $x + $g.MeasureString($s, $f, 4000, $fmt).Width
}
function center($s, $y, $color, $f) { $null = text $s (($W - $g.MeasureString($s, $f, 4000, $fmt).Width) / 2) $y $color $f }
function box($x, $y, $w, $h, $color, $r = 0) {
    $p = New-Object Drawing.Drawing2D.GraphicsPath
    if ($r -gt 0) {
        $d = 2 * $r
        $p.AddArc($x, $y, $d, $d, 180, 90); $p.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
        $p.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90); $p.AddArc($x, $y + $h - $d, $d, $d, 90, 90); $p.CloseFigure()
    } else { $p.AddRectangle((New-Object Drawing.RectangleF($x, $y, $w, $h))) }
    $b = New-Object Drawing.SolidBrush($color); $g.FillPath($b, $p); $b.Dispose(); $p.Dispose()
}

function ease($t) { $t = [Math]::Max(0.0, [Math]::Min(1.0, [double]$t)); if ($t -lt 0.5) { 4 * $t * $t * $t } else { 1 - [Math]::Pow(-2 * $t + 2, 3) / 2 } }
# 0 to 1 over $len seconds from $from
function ramp($from, $len = 0.35) { ease (($t - $from) / $len) }
# fades in at $from and out before $to
function window($from, $to, $len = 0.3) { (ramp $from $len) * (1 - (ramp ($to - $len) $len)) }
function fade($c, $k) { rgb $c.R $c.G $c.B ($c.A * [Math]::Max(0.0, [Math]::Min(1.0, [double]$k))) }
function mix($a, $b, $k) { rgb ($a[0] + ($b[0] - $a[0]) * $k) ($a[1] + ($b[1] - $a[1]) * $k) ($a[2] + ($b[2] - $a[2]) * $k) }
# how much of $s has been typed by time $t, starting at $from, 18 letters a second
function typed($s, $from) { $s.Substring(0, [int][Math]::Max(0, [Math]::Min($s.Length, [Math]::Floor(($t - $from) * 18)))) }
function caret($x, $y) { box $x $y 3 30 (fade $accent (0.55 + 0.45 * [Math]::Cos($t * 2 * [Math]::PI * 1.25))) }
function keycap($label, $x, $y, $k) {
    $w = $g.MeasureString($label, (font 22), 400, $fmt).Width + 28
    box $x ($y + 8 * (1 - $k)) $w 40 (fade $accent $k) 8
    $null = text $label ($x + 14) ($y + 9 + 8 * (1 - $k)) (fade $panel $k) (font 22 'Bold')
}

function editor {
    box 80 50 1120 540 $panel 16
    # tabs and sidebar
    box 290 62 160 40 $bg 8; box 290 62 160 3 $accent
    $null = text 'notes.md' 312 73 $fg (font 20); $null = text 'main.rs' 476 73 $dim (font 20); $null = text 'todo.txt' 602 73 $dim (font 20)
    $null = text 'bamboo/' 104 122 $dim (font 20); $null = text 'notes.md' 124 156 $accent (font 20)
    $null = text 'main.rs' 124 190 $dim (font 20); $null = text 'todo.txt' 124 224 $dim (font 20)
    box 290 100 896 476 $bg

    $mono = font 28; $x = 322
    $a = typed '# Panda plans' 0.4
    $cx = $x; $cy = 132
    if ($a.Length) {
        $cx = text $a.Substring(0, 1) $x 130 $mark (font 38 'Bold')
        if ($a.Length -gt 1) { $cx = text $a.Substring(1) $cx 130 $accent (font 38 'Bold') }
    }
    $b = typed 'Eat **more bamboo**' 1.6
    if ($b.Length) {
        $e = text $b.Substring(0, [Math]::Min(4, $b.Length)) $x 196 $fg $mono
        if ($b.Length -gt 4) { $e = text $b.Substring(4, [Math]::Min(2, $b.Length - 4)) $e 196 $mark $mono }
        if ($b.Length -gt 6) { $e = text $b.Substring(6, [Math]::Min(11, $b.Length - 6)) $e 196 $fg (font 28 'Bold') }
        if ($b.Length -gt 17) { $e = text $b.Substring(17) $e 196 $mark $mono }
        $cx = $e; $cy = 196
    }
    # spell check
    $c = typed 'Fix that speling' 3.3
    if ($c.Length) {
        $from = $x + $g.MeasureString('Fix that ', $mono, 900, $fmt).Width
        $fixed = ramp 6.0 0.25
        $e = text $c.Substring(0, [Math]::Min(9, $c.Length)) $x 250 $fg $mono
        if ($c.Length -gt 9) {
            $e = text $c.Substring(9) $from 250 (fade $fg (1 - $fixed)) $mono
            if ($fixed -gt 0) { $e = text 'spelling' $from 250 (fade $fg $fixed) $mono }
        }
        $cx = $e; $cy = 250
    }
    # word completion
    $d = typed 'Remember to water the bam' 6.4
    if ($d.Length) {
        $e = text $d $x 304 $fg $mono
        $cx = $e; $cy = 304
        $ghost = ramp 8.0
        if ($ghost -gt 0) {
            $taken = ramp 8.9 0.25
            $end = text 'boo' $e 304 (fade $mark ($ghost * (1 - $taken))) $mono
            if ($taken -gt 0) { $null = text 'boo' $e 304 (fade $fg $taken) $mono }
            $cx = $e + ($end - $e) * $taken
            $k = window 8.3 9.5
            if ($k -gt 0) { keycap 'Tab' ($end + 40) 298 $k }
        }
    }
    caret $cx $cy
    $k = ramp 4.2
    if ($k -gt 0 -and $t -lt 6.3) {
        $pen = New-Object Drawing.Pen((fade (rgb 240 112 112) ($k * (1 - (ramp 6.0 0.25)))), 2)
        for ($i = 0; $i -lt 26; $i++) { $g.DrawLine($pen, [single]($from + $i * 4), [single](281 + 4 * ($i % 2)), [single]($from + $i * 4 + 4), [single](281 + 4 * (($i + 1) % 2))) }
        $pen.Dispose()
    }
    $k = window 4.7 6.3
    if ($k -gt 0) {
        $y = 292 + 10 * (1 - $k)
        box $from $y 190 92 (fade $panel $k) 10
        box ($from + 6) ($y + 6) 178 40 (fade $accent (0.3 * $k * (ramp 5.4 0.25))) 6
        $null = text 'spelling' ($from + 18) ($y + 13) (fade $fg $k) (font 24); $null = text 'spewing' ($from + 18) ($y + 55) (fade $dim $k) (font 24)
    }
    # wipe the page before the loop starts over
    $k = ramp 18.9 0.8
    if ($k -gt 0) { box 292 108 892 466 (fade $bg $k) }
    # split view slides in, and back out before the loop
    $k = (ramp 9.7 0.7) * (1 - (ramp 18.8 0.7))
    if ($k -gt 0) {
        $left = 1186 - 410 * $k
        $state = $g.Save(); $g.SetClip((New-Object Drawing.RectangleF(290, 100, 896, 476)))
        box $left 100 410 476 $bg; box $left 100 2 476 $accent
        $code = @(@(@('fn ', $accent), @('main() {', $fg)), @(@('    let ', $accent), @('snack = ', $fg), @('"bamboo"', $str), @(';', $fg)),
            @(@('    println!', $accent), @('("{snack}");', $fg)), @(,@('}', $fg)))
        $y = 130
        foreach ($line in $code) { $e = $left + 24; foreach ($part in $line) { $e = text $part[0] $e $y $part[1] (font 22) }; $y += 36 }
        $g.Restore($state)
    }
    # command palette
    $k = window 11.6 14.6
    if ($k -gt 0) {
        $y = 92 + 38 * $k
        box 376 ($y + 6) 540 270 (rgb 0 0 0 (90 * $k)) 14
        box 370 $y 540 270 (fade $panel $k) 14; box 386 ($y + 16) 508 46 (fade $bg $k) 8
        $q = typed 'theme' 12.2
        $null = text "> $q" 402 ($y + 27) (fade $fg $k) (font 24)
        box 386 ($y + 76 + 46 * (ramp 13.4 0.4)) 508 42 (fade $accent (0.3 * $k)) 8
        $row = 0
        foreach ($name in 'Panda', 'Bamboo Forest', 'Sakura', 'Ocean') {
            $null = text "Theme: $name" 402 ($y + 85 + $row * 46) (fade $fg $k) (font 24); $row++
        }
    }
}

$captions = @(@(0.2, 3.3, 'Markdown styles as you type'), @(3.3, 6.4, 'Spell check with suggestions'), @(6.4, 9.7, 'Tab finishes your words'),
    @(9.7, 11.6, 'Split view'), @(11.6, 14.6, 'Command palette  (Ctrl+Shift+P)'), @(14.6, 19.8, 'Themes'))
# when each theme takes over, one per entry in $themes after the first
$switches = 14.6, 15.4, 16.2, 17.0, 17.8

function draw($t) {
    # crossfade from each theme to the next
    $i = 0
    while ($i -lt $switches.Count -and $t -ge $switches[$i]) { $i++ }
    $new = $themes[$i]; $old = $themes[[Math]::Max(0, $i - 1)]
    $k = if ($i) { ramp $switches[$i - 1] 0.45 } else { 1 }
    $bg = mix $old[1] $new[1] $k; $panel = mix $old[2] $new[2] $k; $fg = mix $old[3] $new[3] $k; $accent = mix $old[4] $new[4] $k
    $mark = fade $fg 0.37; $dim = fade $fg 0.63; $str = rgb 230 190 120
    $g.Clear($bg)
    editor
    foreach ($cap in $captions) {
        $k = window $cap[0] $cap[1] 0.25
        if ($k -le 0) { continue }
        $label = if ($cap[2] -eq 'Themes') { "Themes: $($new[0])" } else { $cap[2] }
        center $label (622 + 10 * (1 - (ramp $cap[0]))) (fade $fg $k) (font 38 'Regular' 'Segoe UI')
    }
}

$bmp = New-Object Drawing.Bitmap($cropW, $cropH)
$g = [Drawing.Graphics]::FromImage($bmp)
$g.SmoothingMode = 'AntiAlias'; $g.TextRenderingHint = 'AntiAlias'
# grid fitting would make moving text jitter, hence plain AntiAlias
$g.TranslateTransform(-64, -34)
$frames = Join-Path $env:TEMP "scribble-frames-$PID"
New-Item -ItemType Directory -Force $frames | Out-Null
try {
    for ($n = 0; $n -lt $fps * $seconds; $n++) {
        draw ($n / $fps)
        $bmp.Save((Join-Path $frames ('{0:d4}.png' -f $n)), [Drawing.Imaging.ImageFormat]::Png)
    }
    ffmpeg -y -loglevel error -framerate $fps -i "$frames\%04d.png" -c:v libx264 -pix_fmt yuv420p -crf 26 -movflags +faststart "$site\demo.mp4"
    if ($LASTEXITCODE -ne 0) { throw 'ffmpeg failed' }
    # poster: the split view moment (11 s)
    ffmpeg -y -loglevel error -i "$frames\0660.png" -q:v 4 "$site\demo.jpg"
    if ($LASTEXITCODE -ne 0) { throw 'ffmpeg failed' }
} finally {
    $g.Dispose(); $bmp.Dispose()
    Remove-Item -Recurse -Force $frames
}
Get-Item "$site\demo.mp4", "$site\demo.jpg" | ForEach-Object { '{0} {1:n0} KB' -f $_.Name, ($_.Length / 1KB) }
