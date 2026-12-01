# Renders the pets' homes sheet the app embeds (assets\pets\nests.png) from its art source assets\pets\nests.html.
# Same method as make-sprites.ps1: headless Edge draws the sheet on a transparent page with its own throwaway profile, removed afterwards.
# -OutDir is for review renders (another folder). The sheet is 2 x 3 cells of 280 x 224 px (the LAYOUT note in nests.html).
param([string]$OutDir = "")
$root = Resolve-Path "$PSScriptRoot\.."
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
if (-not (Test-Path $edge)) { $edge = "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe" }
$prof = Join-Path $env:TEMP "njw-nests-$PID"
$url = "file:///" + ("$root\assets\pets\nests.html" -replace '\\', '/')
if (-not $OutDir) { $OutDir = "$root\assets\pets" }
try {
  $out = "$OutDir\nests.png"
  $p = Start-Process -FilePath $edge -PassThru -Wait -WindowStyle Hidden -ArgumentList @(
    "--headless=new", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1", "--default-background-color=00000000",
    "--user-data-dir=`"$prof`"", "--window-size=560,672", "--virtual-time-budget=6000", "--screenshot=`"$out`"", "`"$url#sheet=nests`"")
  if (-not (Test-Path $out)) { throw "no sheet written for nests (edge exit $($p.ExitCode))" }
  "{0,-8} {1,7:N0} bytes" -f "nests", (Get-Item $out).Length
} finally {
  if (Test-Path $prof) { Remove-Item $prof -Recurse -Force -Confirm:$false }
}
