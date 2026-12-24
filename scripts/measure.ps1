<#
Measures memory and CPU of every process the app owns, WebView2 included, in
three states: window open, window closed but still warm, and tray only.

  .\scripts\measure.ps1                         # release build, throwaway data
  .\scripts\measure.ps1 -Original               # also samples a running original
#>
param(
  [string]$Exe,
  [string]$DataDir = "$PSScriptRoot\..\.cache\measure",
  [int]$SettleSeconds = 10,
  [int]$CpuSeconds = 10,
  [switch]$Original
)
$ErrorActionPreference = 'Stop'
$appId = & "$PSScriptRoot\app-id.ps1"
if (-not $Exe) { $Exe = "$PSScriptRoot\..\target\release\$appId.exe" }
$Exe = (Resolve-Path $Exe).Path
New-Item -ItemType Directory -Force $DataDir | Out-Null
$DataDir = (Resolve-Path $DataDir).Path

Add-Type -TypeDefinition @'
using System; using System.Text; using System.Runtime.InteropServices;
public static class AppWindow {
  delegate bool Callback(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Callback c, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  // Visible main window of a process. Tauri owns helper windows as well, so
  // Process.MainWindowHandle can point at the wrong one.
  public static IntPtr Find(uint pid) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => {
      uint p; GetWindowThreadProcessId(h, out p);
      var c = new StringBuilder(64); GetClassName(h, c, 64);
      if (p == pid && c.ToString() == "Tauri Window" && IsWindowVisible(h)) { found = h; return false; }
      return true;
    }, IntPtr.Zero);
    return found;
  }
  public static void Close(IntPtr h) { PostMessage(h, 0x10, IntPtr.Zero, IntPtr.Zero); }
}
'@

function Get-Tree([int[]]$Roots) {
  $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name
  $ids = [System.Collections.Generic.HashSet[int]]::new($Roots)
  do {
    $before = $ids.Count
    foreach ($p in $all) { if ($ids.Contains([int]$p.ParentProcessId)) { [void]$ids.Add([int]$p.ProcessId) } }
  } while ($ids.Count -gt $before)
  $all | Where-Object { $ids.Contains([int]$_.ProcessId) } | ForEach-Object { [int]$_.ProcessId }
}

function Measure-State([string]$State, [int[]]$Roots) {
  $ids = @(Get-Tree $Roots)
  $cpu0 = @{}; foreach ($p in Get-Process -Id $ids -ErrorAction SilentlyContinue) { $cpu0[$p.Id] = $p.TotalProcessorTime.TotalMilliseconds }
  Start-Sleep -Seconds $CpuSeconds
  $cpu = 0; $private = 0; $detail = @()
  $shared = @{}
  Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Property IDProcess, WorkingSetPrivate | ForEach-Object { $shared[[int]$_.IDProcess] = $_.WorkingSetPrivate }
  $wsPrivate = 0
  foreach ($p in Get-Process -Id $ids -ErrorAction SilentlyContinue) {
    if ($cpu0.ContainsKey($p.Id)) { $cpu += $p.TotalProcessorTime.TotalMilliseconds - $cpu0[$p.Id] }
    $private += $p.PrivateMemorySize64; $wsPrivate += $shared[$p.Id]
    $detail += '{0}:{1:n1}' -f $p.ProcessName, ($p.PrivateMemorySize64 / 1MB)
  }
  [pscustomobject]@{
    State = $State; Processes = $detail.Count
    'Private MB' = [math]::Round($private / 1MB, 1)
    'Private WS MB' = [math]::Round($wsPrivate / 1MB, 1)
    'CPU ms/s' = [math]::Round($cpu / $CpuSeconds, 2)
    Detail = $detail -join '  '
  }
}

$rows = @()
$prefix = $appId.ToUpper()
Set-Item "Env:${prefix}_WARM_SECS" ([string]($CpuSeconds + 6))
# On the other monitor, without taking the focus.
Set-Item "Env:${prefix}_TEST_WINDOW" '1'
$app = Start-Process $Exe -ArgumentList '--data-dir', "`"$DataDir`"" -PassThru
try {
  Start-Sleep -Seconds $SettleSeconds
  $app.Refresh()
  if ($app.HasExited) { throw 'The app exited. Is another instance using this data directory?' }
  $window = [AppWindow]::Find($app.Id)
  if ($window -eq [IntPtr]::Zero) { throw 'The window never became visible' }
  $rows += Measure-State 'open, idle' $app.Id
  [AppWindow]::Close($window)
  Start-Sleep -Seconds 1
  $rows += Measure-State 'closed, warm' $app.Id
  Start-Sleep -Seconds 9
  if ([AppWindow]::Find($app.Id) -ne [IntPtr]::Zero) { throw 'The window is still visible' }
  $rows += Measure-State 'tray only' $app.Id
} finally {
  if (-not $app.HasExited) { Stop-Process -Id $app.Id }
  Remove-Item "Env:${prefix}_WARM_SECS", "Env:${prefix}_TEST_WINDOW"
}
if ($Original) {
  $roots = @(Get-Process | Where-Object { $_.Path -like '*\Super Productivity\*' } | ForEach-Object Id)
  if ($roots) { $rows += Measure-State 'original (as found)' $roots } else { Write-Warning 'The original is not running' }
}
$rows | Format-Table State, Processes, 'Private MB', 'Private WS MB', 'CPU ms/s' -AutoSize
$rows | ForEach-Object { "$($_.State): $($_.Detail)" }
$files = Get-Item $Exe, (Join-Path (Split-Path $Exe) "$appId-cli.exe")
'Program size: {0:n2} MB ({1})' -f (($files | Measure-Object Length -Sum).Sum / 1MB), (($files | ForEach-Object { '{0} {1:n2}' -f $_.Name, ($_.Length / 1MB) }) -join ', ')
