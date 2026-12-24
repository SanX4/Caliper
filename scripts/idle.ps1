# Looks for work done by an idle window: samples every process of the app each
# second and lists the seconds in which one was busy.
#   scripts\idle.ps1 -Exe .cache\dist\caliper.exe [-Seconds 60]
param([string]$Exe, [int]$Seconds = 60, [int]$Above = 5, [string]$Name = 'idle')
$ErrorActionPreference = 'Stop'
$appId = & "$PSScriptRoot\app-id.ps1"
if (-not $Exe) { $Exe = "$PSScriptRoot\..\target\release\$appId.exe" }
$data = "$PSScriptRoot\..\.cache\$Name"
New-Item -ItemType Directory -Force $data | Out-Null
Set-Item "Env:$($appId.ToUpper())_TEST_WINDOW" '1'
$app = Start-Process (Resolve-Path $Exe).Path -ArgumentList '--data-dir', "`"$((Resolve-Path $data).Path)`"" -PassThru
try {
  $before = @{}; $total = @{}; $kind = @{}; $all = 0
  $clock = [Diagnostics.Stopwatch]::StartNew()
  for ($i = 0; $i -le $Seconds; $i++) {
    while ($clock.Elapsed.TotalSeconds -lt $i) { Start-Sleep -Milliseconds 20 }
    # Later on there are no new processes.
    if ($i -lt 5 -or $i % 20 -eq 0) {
      $list = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, CommandLine
      $kind[$app.Id] = 'app'
      do {
        $count = $kind.Count
        foreach ($p in $list) {
          $id = [int]$p.ProcessId
          if (-not $kind.ContainsKey($id) -and $kind.ContainsKey([int]$p.ParentProcessId)) {
            $kind[$id] = if ($p.CommandLine -match '--type=([\w-]+)') { $matches[1] } else { 'browser' }
          }
        }
      } while ($kind.Count -gt $count)
    }
    $busy = foreach ($p in Get-Process -Id @($kind.Keys) -ErrorAction SilentlyContinue) {
      $now = $p.TotalProcessorTime.TotalMilliseconds
      if ($before.ContainsKey($p.Id)) {
        $ms = $now - $before[$p.Id]
        if ($i -gt 5) { $total[$p.Id] += $ms; $all += $ms }
        if ($ms -gt $Above) { '{0} {1:n0} ms' -f $kind[$p.Id], $ms }
      }
      $before[$p.Id] = $now
    }
    if ($busy) { '{0,4} s: {1}' -f $i, ($busy -join ', ') }
  }
  'After the first 5 s: {0:n1} ms/s; {1}' -f ($all / ($Seconds - 5)), (($total.Keys | ForEach-Object { '{0} {1:n1}' -f $kind[$_], ($total[$_] / ($Seconds - 5)) }) -join ', ')
} finally { Stop-Process -Id $app.Id -ErrorAction SilentlyContinue }
