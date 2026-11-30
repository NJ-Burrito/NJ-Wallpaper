# Renders the design-mock screenshots in docs\design with headless Edge, one at a time (own throwaway profile, removed after).
# Window = the app's default size 960 x 680 (+ 16 x 39 px of headless frame is not added: --window-size is the viewport).
$root = Resolve-Path "$PSScriptRoot\.."
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
if (-not (Test-Path $edge)) { $edge = "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe" }
$prof = Join-Path $env:TEMP "njw-shots-$PID"
$page = "file:///" + ("$root\docs\design\settings-mock.html" -replace '\\', '/')
$shots = [ordered]@{
  "mock-en-dark"        = "?lang=en&theme=dark&tab=library&bare=1"
  "mock-ar-dark"        = "?lang=ar&theme=dark&tab=library&bare=1"
  "mock-en-light"       = "?lang=en&theme=light&tab=playback&bare=1"
  "mock-ar-light-pet"   = "?lang=ar&theme=light&tab=pet&bare=1"
  "mock-en-dark-states" = "?lang=en&theme=dark&tab=states&bare=1"
}
try {
  foreach ($name in $shots.Keys) {
    $out = "$root\docs\design\$name.png"
    if (Test-Path $out) { Remove-Item $out -Force }
    $size = if ($name -like "*states*") { "960,860" } else { "960,680" }
    $p = Start-Process -FilePath $edge -PassThru -Wait -WindowStyle Hidden -ArgumentList @(
      "--headless=new", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1",
      "--user-data-dir=`"$prof`"", "--window-size=$size", "--virtual-time-budget=2500", "--screenshot=`"$out`"", "`"$page$($shots[$name])`"")
    if (-not (Test-Path $out)) { throw "no screenshot for $name (edge exit $($p.ExitCode))" }
    "{0,-22} {1,8:N0} bytes" -f $name, (Get-Item $out).Length
  }
} finally {
  if (Test-Path $prof) { Remove-Item $prof -Recurse -Force -Confirm:$false }
}
