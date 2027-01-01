# Builds the Android app for others and signs it: .cache\android\out\Caliper-<version>-android-arm64.apk
#   .\scripts\android-release.ps1 [-Key <file>]
#
# The first run makes the key and asks for a password for it; every run asks for
# it again, once, and also signs the list of the release with it, for the updates
# on Windows. Neither is ever written down. Android takes a new version only with
# the key of the one before, so without the file or its password nobody who has
# the app can be given another one: keep a copy of both somewhere else.
param([string]$Key)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\android-env.ps1"
if (-not $Key) { $Key = Join-Path (Split-Path $root) 'Caliper key\caliper-release.p12' }
$Key = [IO.Path]::GetFullPath($Key)
if ($Key.StartsWith("$root\", [StringComparison]::OrdinalIgnoreCase)) { throw 'Keep the key outside the project folder: it must never get into the repository.' }

$keytool = (Get-Command keytool -ErrorAction SilentlyContinue).Source
if (-not $keytool) { $keytool = "$env:JAVA_HOME\bin\keytool.exe" }
$version = (Get-Content "$root\src-tauri\tauri.conf.json" -Raw | ConvertFrom-Json).version
$out = "$android\out"
New-Item -ItemType Directory -Force $out | Out-Null

# First, for it may fail; the password is asked for once there is something to sign.
Push-Location "$root\android"
try {
  # What it only remarks goes to the error stream as well.
  $ErrorActionPreference = 'Continue'
  gradle :app:assembleRelease --console=plain -q
  if ($LASTEXITCODE) { throw 'The build failed' }
} finally { Pop-Location }

$new = -not (Test-Path $Key)
if ($new) { "Making the key $Key. Choose a password of 6 letters or more." }
$typed = Read-Host 'Password of the key' -AsSecureString
# For the tools below, which are its only readers.
$env:CALIPER_KEY_PASSWORD = (New-Object Net.NetworkCredential '', $typed).Password
try {
  if ($new) {
    New-Item -ItemType Directory -Force (Split-Path $Key) | Out-Null
    & $keytool -genkeypair -keystore $Key -storetype PKCS12 -alias caliper -keyalg RSA -keysize 3072 -validity 10950 -dname 'CN=Caliper' -storepass:env CALIPER_KEY_PASSWORD
    if ($LASTEXITCODE -or -not (Test-Path $Key)) { throw 'The key was not made' }
  }
  $tools = Get-ChildItem "$env:ANDROID_HOME\build-tools" -Directory | Select-Object -Last 1
  $apk = "$out\Caliper-$version-android-arm64.apk"
  & "$($tools.FullName)\apksigner.bat" sign --v4-signing-enabled false --ks $Key --ks-key-alias caliper --ks-pass env:CALIPER_KEY_PASSWORD --out $apk "$root\android\app\build\outputs\apk\release\app-release-unsigned.apk"
  if ($LASTEXITCODE) { throw 'The app was not signed' }
  & "$($tools.FullName)\apksigner.bat" verify --print-certs $apk
  if ($LASTEXITCODE) { throw 'The signature does not hold' }
  # Beside what installer\package.ps1 made of the same version.
  $release = "$root\target\dist\release"
  if (Test-Path "$release\*-$version-windows-*") {
    Copy-Item $apk $release
    $sums = Get-ChildItem $release -File | Where-Object Name -notlike 'SHA256SUMS*' | Sort-Object Name | ForEach-Object {
      '{0}  {1}' -f (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower(), $_.Name
    }
    [IO.File]::WriteAllText("$release\SHA256SUMS.txt", ($sums -join "`n") + "`n", (New-Object Text.UTF8Encoding $false))
    # Without it, no installed copy on Windows takes the update.
    & (Join-Path (Split-Path $keytool) 'java.exe') "$PSScriptRoot\SignList.java" $Key "$release\SHA256SUMS.txt"
    if ($LASTEXITCODE) { throw 'The list was not signed' }
    node "$PSScriptRoot\release-check.mjs" $release
    if ($LASTEXITCODE) { throw 'The release is not complete' }
  }
} finally { Remove-Item Env:CALIPER_KEY_PASSWORD -ErrorAction SilentlyContinue }
"ready: $apk ($([math]::Round((Get-Item $apk).Length / 1MB, 1)) MB)"
