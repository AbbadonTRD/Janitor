# Measures how long Janitor takes from the start of the process to the list on the screen.
# Starts only janitor.exe and ends only the processes it started itself.
# A busy PC makes the numbers useless, so each start waits a while for a quiet moment.
# The column "cpu" shows how busy the PC was right before it.
#
#   bench\start.ps1          10 starts with your saved list, 3 with an empty data folder
#   bench\start.ps1 -Once    a single start, for the first one after a reboot
param(
  [int]$Saved = 10,
  [int]$Empty = 3,
  [switch]$Once,
  # Data folder for the starts with a saved list. Without it the real one is used.
  [string]$Data = '',
  # Longest wait for a quiet moment before each start, in seconds.
  [int]$Patience = 15
)
$ErrorActionPreference = 'Stop'
$exe = Join-Path $PSScriptRoot '..\target\release\janitor.exe'
if (-not (Test-Path $exe)) { throw 'janitor.exe is missing. Build it first: cd ui; npm run app' }
if (Get-Process janitor -ErrorAction SilentlyContinue) { throw 'Janitor is already running. Close it first.' }

$goals = [ordered]@{ list = 1000; fresh = 3000 }
$quiet = 30
$counter = New-Object Diagnostics.PerformanceCounter 'Processor', '% Processor Time', '_Total'
$temp = Join-Path $env:TEMP ('janitor-bench-' + [guid]::NewGuid().ToString('N'))
[void](New-Item -ItemType Directory $temp)
$before = $env:JANITOR_DATA, $env:JANITOR_BENCH, $env:JANITOR_T0

function Wait-Quiet {
  [void]$counter.NextValue()
  $clock = [Diagnostics.Stopwatch]::StartNew()
  do { Start-Sleep -Milliseconds 700; $load = [int]$counter.NextValue() } while ($load -gt $quiet -and $clock.Elapsed.TotalSeconds -lt $Patience)
  $load
}

function Measure-Start([string]$Folder) {
  $load = Wait-Quiet
  $marks = Join-Path $temp ([guid]::NewGuid().ToString('N') + '.txt')
  $env:JANITOR_DATA = $Folder
  $env:JANITOR_BENCH = $marks
  $env:JANITOR_T0 = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
  $app = Start-Process $exe -PassThru
  $run = [ordered]@{ cpu = $load; main = $null; page = $null; list = $null; fresh = $null }
  $clock = [Diagnostics.Stopwatch]::StartNew()
  while ($null -eq $run.fresh -and $clock.ElapsedMilliseconds -lt 20000 -and -not $app.HasExited) {
    Start-Sleep -Milliseconds 25
    foreach ($line in @(Get-Content $marks -ErrorAction SilentlyContinue)) {
      if ($line -match '^(\w+)=(\d+)$' -and $Matches[1] -ne 'cpu' -and $run.Contains($Matches[1])) { $run[$Matches[1]] = [int]$Matches[2] }
    }
  }
  # Closing the window lets the app save its state. Only a hanging one is ended.
  if (-not $app.HasExited) {
    [void]$app.CloseMainWindow()
    if (-not $app.WaitForExit(3000)) { Stop-Process -Id $app.Id }
  }
  Start-Sleep -Milliseconds 500
  [pscustomobject]$run
}

function Show-Result([string]$Title, [object[]]$Runs) {
  "`n$Title"
  ($Runs | Format-Table -AutoSize | Out-String).Trim()
  $busy = @($Runs | Where-Object { $_.cpu -gt $quiet }).Count
  if ($busy) { "The PC was busy before $busy of $($Runs.Count) starts, so the times are too high." }
  foreach ($mark in $goals.Keys) {
    $times = @($Runs | ForEach-Object { $_.$mark } | Where-Object { $null -ne $_ } | Sort-Object)
    if ($times.Count -lt $Runs.Count) { "${mark}: missing in $($Runs.Count - $times.Count) of $($Runs.Count) starts"; continue }
    $middle = [int][math]::Floor($times.Count / 2)
    $median = if ($times.Count % 2) { $times[$middle] } else { [int](($times[$middle - 1] + $times[$middle]) / 2) }
    $verdict = if ($median -le $goals[$mark]) { 'reached' } else { 'MISSED' }
    "${mark}: median $median ms, from $($times[0]) to $($times[-1]) ms, goal $($goals[$mark]) ms $verdict"
  }
}

try {
  if ($Once) { Show-Result 'One start, in ms' @(Measure-Start $Data); return }
  # The first start may still fill the list, so it does not count.
  [void](Measure-Start $Data)
  Show-Result "$Saved starts with a saved list, in ms" @(1..$Saved | ForEach-Object { Measure-Start $Data })
  Show-Result "$Empty starts with an empty data folder, in ms" @(1..$Empty | ForEach-Object { Measure-Start (Join-Path $temp "empty-$_") })
} finally {
  $env:JANITOR_DATA, $env:JANITOR_BENCH, $env:JANITOR_T0 = $before
  Remove-Item $temp -Recurse -Force -ErrorAction SilentlyContinue
}
