# Dot-source before building the Android app: as env.ps1, and the Android tools
# with all that they write stay inside the project folder as well.
#   . .\scripts\android-env.ps1
. "$PSScriptRoot\env.ps1"
$android = "$root\.cache\android"
$env:ANDROID_HOME = "$android\sdk"
$env:ANDROID_SDK_ROOT = $env:ANDROID_HOME
$env:ANDROID_USER_HOME = "$android\user"
$env:ANDROID_NDK_HOME = "$env:ANDROID_HOME\ndk\30.0.16248370"
$env:GRADLE_USER_HOME = "$android\gradle"
# Only real phones: adb would otherwise take any program that listens on a port
# from 5555 on for an emulator, and keep knocking there.
$env:ADB_LOCAL_TRANSPORT_MAX_PORT = '5553'
# Java looks for its home and temp folders on drive C unless told otherwise.
$env:JAVA_TOOL_OPTIONS = "`"-Duser.home=$android\home`" `"-Djava.io.tmpdir=$env:TEMP`""
$env:Path = "$env:ANDROID_HOME\platform-tools;$android\gradle-9.9.4\bin;$env:Path"
New-Item -ItemType Directory -Force $env:ANDROID_HOME, $env:ANDROID_USER_HOME, $env:GRADLE_USER_HOME, "$android\home" | Out-Null
