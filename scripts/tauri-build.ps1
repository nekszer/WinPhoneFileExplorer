& (Join-Path $PSScriptRoot 'winsdk-env.ps1')
Set-Location (Split-Path $PSScriptRoot -Parent)
$tauri = Join-Path (Get-Location) 'node_modules\.bin\tauri.cmd'
& $tauri build @args
exit $LASTEXITCODE
