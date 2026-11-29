param([int]$Seconds = 45, [string]$Out = "$PSScriptRoot\..\measurements\frog-raw.json")
# Frog budgets: still + active frog <= 3 % CPU and <= +10 MB over the still without the frog;
# paused = the paused baseline. Runs the INSTALLED exe (a copy elsewhere would self-install and exit).
# Keeps the user's config.toml: backed up before, restored after.
$exe = "$env:LOCALAPPDATA\NJ-Wallpaper\NJ-Wallpaper.exe"
$cfg = "$env:APPDATA\NJ-Wallpaper\config.toml"
$bak = "$cfg.bench-backup"; Copy-Item $cfg $bak -Force
$lib = "$env:USERPROFILE\Pictures\NJ-Wallpaper"
Add-Type -AssemblyName System.Windows.Forms
$mon = [System.Windows.Forms.Screen]::PrimaryScreen.DeviceName
function Write-Cfg($file, $paused, $pet) {
@"
quality = "Balanced"
paused = $paused
library = '$lib'
lang = "En"
[auto_pause]
fullscreen = false
covered = false
battery = false
[pet]
enabled = $pet
bubbles = true
hunt = true
[screens.'$mon']
file = '$lib\$file'
fit = "Fill"
"@ | Set-Content $cfg -Encoding utf8NoBOM
}
$runs = @(
  @{ l = "still, no frog";        f = "Meadow.jpg";  p = "false"; pet = "false" },
  @{ l = "still + frog";          f = "Meadow.jpg";  p = "false"; pet = "true" },
  @{ l = "still paused + frog";   f = "Meadow.jpg";  p = "true";  pet = "true" },
  @{ l = "video Balanced + frog"; f = "Fractal.mp4"; p = "false"; pet = "true" }
)
$res = @()
try {
  foreach ($r in $runs) {
    Write-Cfg $r.f $r.p $r.pet
    $res += & "$PSScriptRoot\measure.ps1" -Exe $exe -Label $r.l -Seconds $Seconds
  }
} finally {
  Copy-Item $bak $cfg -Force; Remove-Item $bak
}
$res | ConvertTo-Json | Set-Content $Out -Encoding utf8NoBOM
$res | Format-Table label, proc_cpu_pct, dwm_cpu_pct, ws_mb, private_mb, gpu3d_pct, closed_gracefully -AutoSize | Out-String -Width 220
