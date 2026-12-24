<#
.SYNOPSIS
Builds everything a Caliper release offers for download, into target\dist\release:
the setup program, the portable zip and SHA256SUMS.txt.

.DESCRIPTION
Needs Rust, Node and Inno Setup 6.6 or newer. The version and the name come from
src-tauri\tauri.conf.json, the texts from ui\src\i18n.

.PARAMETER SkipBuild
Package the programs already in .cache\dist instead of building them again.

.PARAMETER Name
.PARAMETER Id
.PARAMETER Programs
.PARAMETER Out
For scripts\installer-check.mjs: makes only a setup with another name and id, from
the programs in another folder, as this file.
#>
[CmdletBinding()]
param([switch]$SkipBuild, [string]$Name, [string]$Id, [string]$Programs, [string]$Out)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$utf8 = New-Object Text.UTF8Encoding $false
$config = [IO.File]::ReadAllText("$repo\src-tauri\tauri.conf.json") | ConvertFrom-Json
$version = $config.version
if (-not $Name) { $Name = $config.productName }
if (-not $Programs) { $Programs = "$repo\.cache\dist" }

$compiler = @(
    (Get-Command iscc.exe -ErrorAction SilentlyContinue | ForEach-Object Source)
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $compiler) { throw 'Inno Setup was not found. Get it from https://jrsoftware.org/isdl.php' }

if (-not $SkipBuild) {
    # npm and cargo report progress on stderr, which must not count as an error.
    $ErrorActionPreference = 'Continue'
    & "$repo\scripts\build.ps1" -Out $Programs
    $ErrorActionPreference = 'Stop'
}

$work = if ($Out) { "$Out.work" } else { "$repo\target\dist" }
$release = "$work\release"
$stage = "$work\stage"
$files = "$stage\$Name-$version-portable"
foreach ($folder in $release, $stage) {
    if (Test-Path $folder) { Remove-Item $folder -Recurse -Force }
}
New-Item -ItemType Directory -Force $release, $files | Out-Null

# Text files get Windows line endings, so every editor shows them properly.
function Copy-Text([string]$from, [string]$to) {
    $text = [IO.File]::ReadAllText($from).Replace('{VERSION}', $version)
    [IO.File]::WriteAllText($to, ($text -replace "`r?`n", "`r`n"), $utf8)
}
Copy-Item "$Programs\caliper.exe", "$Programs\caliper-cli.exe" $files
Copy-Text "$repo\LICENSE" "$files\LICENSE.txt"
Copy-Text "$repo\THIRD-PARTY-LICENSES.txt" "$files\THIRD-PARTY-LICENSES.txt"
Copy-Text "$PSScriptRoot\README.txt" "$files\README.txt"

# The app's translations hold the setup's own texts. Some replace a message of
# Inno Setup, the others are read by the script.
$replaces = @{ 'setup.welcome' = 'WelcomeLabel2'; 'setup.license' = 'LicenseLabel3'; 'setup.finish' = 'FinishedLabel', 'FinishedLabelNoIcons' }
$messages = @('[Messages]')
$custom = @('[CustomMessages]')
foreach ($language in @(@('en', 'english'), @('fa', 'farsi'))) {
    $texts = [IO.File]::ReadAllText("$repo\ui\src\i18n\$($language[0]).json") | ConvertFrom-Json
    foreach ($text in $texts.PSObject.Properties | Where-Object Name -Like 'setup.*') {
        $value = $text.Value.Replace('{app}', $Name).Replace('{quit}', $texts.'tray.quit')
        if ($replaces.ContainsKey($text.Name)) {
            foreach ($message in $replaces[$text.Name]) { $messages += "$($language[1]).$message=$value" }
        } else {
            $custom += "$($language[1]).$($text.Name.Replace('.', '_'))=$value"
        }
    }
}
$words = "$stage\words.iss"
[IO.File]::WriteAllLines($words, [string[]]($messages + $custom), (New-Object Text.UTF8Encoding $true))

# In a Persian window plain English text would run from right to left.
$rtf = [IO.File]::ReadAllText("$repo\LICENSE") -replace '([\\{}])', '\$1' -replace "`r?`n", "\par`r`n"
[IO.File]::WriteAllText("$stage\license.rtf", "{\rtf1\ansi\deff0{\fonttbl{\f0 Segoe UI;}}\fs18\ltrpar\ql $rtf}", $utf8)

# The setup is made first: an installed copy must not carry portable.txt.
$setup = "$Name-$version-windows-x64-setup".Replace(' ', '-')
[string[]]$more = "/DAppName=$Name"
if ($Id) { $more += "/DAppGuid=$Id" }
& $compiler /Qp "/DAppVersion=$version" "/DSourceDir=$files" "/DOutputDir=$release" "/DOutputName=$setup" "/DWordsFile=`"$words`"" "/DLicenseLtr=$stage\license.rtf" @more "$PSScriptRoot\caliper.iss"
if ($LASTEXITCODE -ne 0) { throw 'Inno Setup failed.' }
if ($Out) {
    Move-Item "$release\$setup.exe" $Out -Force
    Remove-Item $work -Recurse -Force
    return
}

Copy-Text "$PSScriptRoot\portable.txt" "$files\portable.txt"
Compress-Archive -Path $files -DestinationPath "$release\$Name-$version-windows-x64-portable.zip" -CompressionLevel Optimal

$sums = Get-ChildItem $release -File | Sort-Object Name | ForEach-Object {
    '{0}  {1}' -f (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower(), $_.Name
}
[IO.File]::WriteAllText("$release\SHA256SUMS.txt", ($sums -join "`n") + "`n", $utf8)

Remove-Item $stage -Recurse -Force
Get-ChildItem $release | Select-Object Name, Length | Format-Table -AutoSize
Get-Content "$release\SHA256SUMS.txt"
