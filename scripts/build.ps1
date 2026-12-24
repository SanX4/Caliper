# Builds the UI and the programs, and puts them into target\release, or into
# the folder given with -Out. Programs that are running there keep running:
# they are moved aside, and the app deletes them the next time it starts.
param([switch]$Debug, [string]$Out)
# Native tools report progress on stderr, so failures are read from exit codes.
. "$PSScriptRoot\env.ps1"
$profileName = if ($Debug) { 'debug' } else { 'release' }
if (-not $Out) { $Out = "$root\target\$profileName" }
Push-Location "$root\ui"
try { npm run build; if ($LASTEXITCODE) { throw 'UI build failed' } } finally { Pop-Location }
$appId = & "$PSScriptRoot\app-id.ps1"
# Built elsewhere, because a linker cannot write to a program that is running.
$env:CARGO_TARGET_DIR = "$root\.cache\rel"
# Messages about errors in the programs name source files. Where those are on
# this computer is nobody's business. The last one that fits counts.
$short = @{ $root = 'src'; "$env:CARGO_HOME\registry\src" = 'crates'; "$(rustc --print sysroot)" = 'rust' }
$flags = @($short.GetEnumerator() | Sort-Object { $_.Key.Length } | ForEach-Object { "--remap-path-prefix=$($_.Key)=$($_.Value)" })
# With the C runtime inside: a fresh Windows does not have it.
$flags += '-Ctarget-feature=+crt-static'
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f
Push-Location $root
try {
  [string[]]$profileArgs = if (-not $Debug) { '--release' }
  # Without custom-protocol the app would look for the dev server.
  cargo build @profileArgs -p "$appId-cli" -p $appId --features "$appId/custom-protocol"
  if ($LASTEXITCODE) { throw 'Rust build failed' }
} finally { Pop-Location; Remove-Item Env:CARGO_TARGET_DIR, Env:CARGO_ENCODED_RUSTFLAGS }
New-Item -ItemType Directory -Force $Out | Out-Null
foreach ($name in $appId, "$appId-cli") {
  $to = Join-Path $Out "$name.exe"
  if (Test-Path $to) {
    try { Remove-Item $to -ErrorAction Stop } catch {
      Move-Item $to "$to.old$([DateTime]::Now.Ticks)"
      Write-Host "$name.exe was running. Start it again to use the new one."
    }
  }
  Copy-Item "$root\.cache\rel\$profileName\$name.exe" $to
  if ($Debug) { continue }
  $bytes = [IO.File]::ReadAllBytes($to)
  if ([Text.Encoding]::ASCII.GetString($bytes) -match '(?i)vcruntime\d+\.dll') { throw "$name.exe needs the Visual C++ runtime" }
  foreach ($encoding in [Text.Encoding]::GetEncoding(28591), [Text.Encoding]::Unicode) {
    foreach ($folder in $root, $env:USERPROFILE) {
      if ($encoding.GetString($bytes).IndexOf($folder, [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "$name.exe names the folder $folder" }
    }
  }
}
