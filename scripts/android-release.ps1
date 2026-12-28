# Builds the Android app for others and signs it: .cache\android\out\Caliper-<version>-android-arm64.apk
#   .\scripts\android-release.ps1 [-Key <file>]
#
# The first run makes the key and asks for a password for it; every run asks for
# it again. Neither is ever written down. Android takes a new version only with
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

if (-not (Test-Path $Key)) {
  New-Item -ItemType Directory -Force (Split-Path $Key) | Out-Null
  "Making the key $Key. Choose a password of 6 letters or more."
  & $keytool -genkeypair -keystore $Key -storetype PKCS12 -alias caliper -keyalg RSA -keysize 3072 -validity 10950 -dname 'CN=Caliper'
  if ($LASTEXITCODE -or -not (Test-Path $Key)) { throw 'The key was not made' }
}
$tools = Get-ChildItem "$env:ANDROID_HOME\build-tools" -Directory | Select-Object -Last 1
$apk = "$out\Caliper-$version-android-arm64.apk"
'Signing. Type the password of the key.'
& "$($tools.FullName)\apksigner.bat" sign --v4-signing-enabled false --ks $Key --ks-key-alias caliper --out $apk "$root\android\app\build\outputs\apk\release\app-release-unsigned.apk"
if ($LASTEXITCODE) { throw 'The app was not signed' }
& "$($tools.FullName)\apksigner.bat" verify --print-certs $apk
if ($LASTEXITCODE) { throw 'The signature does not hold' }
# Beside what installer\package.ps1 made of the same version.
$release = "$root\target\dist\release"
if (Test-Path "$release\*-$version-windows-*") {
  Copy-Item $apk $release
  $sums = Get-ChildItem $release -File | Where-Object Name -ne 'SHA256SUMS.txt' | Sort-Object Name | ForEach-Object {
    '{0}  {1}' -f (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower(), $_.Name
  }
  [IO.File]::WriteAllText("$release\SHA256SUMS.txt", ($sums -join "`n") + "`n", (New-Object Text.UTF8Encoding $false))
}
"ready: $apk ($([math]::Round((Get-Item $apk).Length / 1MB, 1)) MB)"
