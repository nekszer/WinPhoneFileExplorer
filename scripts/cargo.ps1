$ErrorActionPreference = 'Stop'
& (Join-Path $PSScriptRoot 'winsdk-env.ps1')
Set-Location (Split-Path $PSScriptRoot -Parent)
& cargo @args
exit $LASTEXITCODE
