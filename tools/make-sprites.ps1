# Renders the pet sprite sheets the app embeds, from the one art source assets\pets\pets.html.
# Headless Edge draws each sheet on a transparent page; its own throwaway profile is removed afterwards.
# -Page / -OutDir / -Only are for review renders (another page file, another folder, some animals).
param([string]$Page = "pets.html", [string]$OutDir = "", [string[]]$Only = @())
$root = Resolve-Path "$PSScriptRoot\.."
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
if (-not (Test-Path $edge)) { $edge = "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe" }
$prof = Join-Path $env:TEMP "njw-sprites-$PID"
$url = "file:///" + ("$root\assets\pets\$Page" -replace '\\', '/')
if (-not $OutDir) { $OutDir = "$root\assets\pets" }
# cell = 160 px; animals seen from above: 8 headings x one row per pose; the standing penguin: front/side/back x one row per pose.
# The row counts are LAYOUT in pets.html (and ROWS in src/pet/draw.rs): frog 6, cricket 12, lizard 7, penguin 10; frogcheeks (the frog's two rump cheeks, left / right) 2.
$sheets = [ordered]@{ frog = "1280,960"; frogcheeks = "1280,320"; cricket = "1280,1920"; lizard = "1280,1120"; penguin = "480,1600" }
try {
  foreach ($name in $sheets.Keys) {
    if ($Only.Count -and ($Only -notcontains $name)) { continue }
    $out = "$OutDir\$name.png"
    $p = Start-Process -FilePath $edge -PassThru -Wait -WindowStyle Hidden -ArgumentList @(
      "--headless=new", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1", "--default-background-color=00000000",
      "--user-data-dir=`"$prof`"", "--window-size=$($sheets[$name])", "--virtual-time-budget=6000", "--screenshot=`"$out`"", "`"$url#sheet=$name`"")
    if (-not (Test-Path $out)) { throw "no sheet written for $name (edge exit $($p.ExitCode))" }
    "{0,-8} {1,7:N0} bytes" -f $name, (Get-Item $out).Length
  }
} finally {
  if (Test-Path $prof) { Remove-Item $prof -Recurse -Force -Confirm:$false }
}
