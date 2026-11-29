# Renders the pet sprite sheets the app embeds, from the one art source assets\pets\pets.html.
# Headless Edge draws each sheet on a transparent page; its own throwaway profile is removed afterwards.
$root = Resolve-Path "$PSScriptRoot\.."
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
if (-not (Test-Path $edge)) { $edge = "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe" }
$prof = Join-Path $env:TEMP "njw-sprites-$PID"
$page = "file:///" + ("$root\assets\pets\pets.html" -replace '\\', '/')
# cell = 160 px; animals seen from above: 8 headings x 3 rows; the standing penguin: 3 views x 2 rows
$sheets = @{ frog = "1280,480"; cricket = "1280,480"; lizard = "1280,480"; penguin = "480,320" }
try {
  foreach ($name in $sheets.Keys) {
    $out = "$root\assets\pets\$name.png"
    $p = Start-Process -FilePath $edge -PassThru -Wait -WindowStyle Hidden -ArgumentList @(
      "--headless=new", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1", "--default-background-color=00000000",
      "--user-data-dir=`"$prof`"", "--window-size=$($sheets[$name])", "--virtual-time-budget=1500", "--screenshot=`"$out`"", "`"$page#sheet=$name`"")
    if (-not (Test-Path $out)) { throw "no sheet written for $name (edge exit $($p.ExitCode))" }
    "{0,-8} {1,7:N0} bytes" -f $name, (Get-Item $out).Length
  }
} finally {
  if (Test-Path $prof) { Remove-Item $prof -Recurse -Force -Confirm:$false }
}
