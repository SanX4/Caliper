# The name of the programs, from the app's own settings.
(Get-Content -Raw "$PSScriptRoot\..\src-tauri\tauri.conf.json" | ConvertFrom-Json).identifier.Split('.')[1]
