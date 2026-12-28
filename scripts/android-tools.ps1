# Downloads what the Android app is built with into .cache\android: the Android
# SDK and NDK (about 0.9 GB), Gradle, and the Rust target. Run it once.
# Running it accepts the licence of the Android SDK:
# https://developer.android.com/studio/terms
#
# The packages are fetched by hand because Google's own tool for it reports how
# it is used and writes outside the project folder.
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\android-env.ps1"
Add-Type -AssemblyName System.IO.Compression.FileSystem
$dl = "$android\dl"
New-Item -ItemType Directory -Force $dl, "$env:ANDROID_HOME\licenses" | Out-Null

$google = 'https://dl.google.com/android/repository'
$packages = @(
  @{ url = "$google/platform-tools_r37.0.4-win.zip"; sha1 = '1f41bf0a29e264e62226a9800c7e5b7c0f2b39e8'; to = 'sdk\platform-tools' }
  @{ url = "$google/platform-37.2_r02.zip"; sha1 = 'd52b3062af96f7c4dfdca5a479cd1db33ae83762'; to = 'sdk\platforms\android-37.2' }
  @{ url = "$google/build-tools_r37_windows.zip"; sha1 = 'e9c97e26b5b5678002e9d3fed632c841ae62d99f'; to = 'sdk\build-tools\37.0.0' }
  @{ url = "$google/android-ndk-r30-windows.zip"; sha1 = '9bf167a1985fa7d4a036186b78f702eab9179408'; to = 'sdk\ndk\30.0.16248370' }
  @{ url = 'https://services.gradle.org/distributions/gradle-9.9.4-bin.zip'; to = 'gradle-9.9.4' }
) | Where-Object { -not (Test-Path "$android\$($_.to)") }

# All at once.
$fetch = @($packages | ForEach-Object { $_.zip = "$dl\$(Split-Path $_.url -Leaf)"; $_ } | Where-Object { -not (Test-Path $_.zip) } |
  ForEach-Object { '-o', $_.zip, $_.url })
if ($fetch) { curl.exe -sSfL --retry 3 --parallel @fetch; if ($LASTEXITCODE) { throw 'A download failed' } }

foreach ($p in $packages) {
  $sum = $p.sha1
  $kind = 'SHA1'
  if (-not $sum) { $kind = 'SHA256'; $sum = (curl.exe -sSfL "$($p.url).sha256").Trim() }
  if ((Get-FileHash $p.zip -Algorithm $kind).Hash -ne $sum) { Remove-Item $p.zip; throw "Wrong checksum: $($p.url)" }
  $new = "$dl\new"
  if (Test-Path $new) { Remove-Item -Recurse -Force $new }
  [IO.Compression.ZipFile]::ExtractToDirectory($p.zip, $new)
  New-Item -ItemType Directory -Force (Split-Path "$android\$($p.to)") | Out-Null
  Move-Item (Get-ChildItem $new -Directory | Select-Object -First 1).FullName "$android\$($p.to)"
  Remove-Item -Recurse -Force $new
  "ready: $($p.to)"
}
Set-Content -Encoding ascii "$env:ANDROID_HOME\licenses\android-sdk-license" '24333f8a63b6825ea9c5514f83c2829b004d1fee'
# It says on the error stream what it does, which is no error.
$ErrorActionPreference = 'Continue'
rustup target add aarch64-linux-android
