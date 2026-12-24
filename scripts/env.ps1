# Dot-source before building: keeps every download, cache and temp file inside
# the project folder, nothing on drive C.
#   . .\scripts\env.ps1
$root = Split-Path $PSScriptRoot -Parent
$env:CARGO_HOME = "$root\.cache\cargo"
$env:npm_config_cache = "$root\.cache\npm"
$env:TEMP = "$root\.cache\tmp"
$env:TMP = $env:TEMP
New-Item -ItemType Directory -Force $env:CARGO_HOME, $env:npm_config_cache, $env:TEMP | Out-Null
