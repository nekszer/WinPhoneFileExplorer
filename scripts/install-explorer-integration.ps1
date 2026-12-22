param(
  [string]$ExePath,
  [switch]$Uninstall
)

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path $PSScriptRoot -Parent
if (-not $ExePath) {
  $ExePath = Join-Path $repoRoot 'target\release\wmexplorer.exe'
}

$keys = @(
  @{ Path = 'HKCU:\Software\Classes\Directory\shell\wmexplorer'; Arg = '%1' },
  @{ Path = 'HKCU:\Software\Classes\Directory\Background\shell\wmexplorer'; Arg = '%V' },
  @{ Path = 'HKCU:\Software\Classes\Drive\shell\wmexplorer'; Arg = '%1' }
)

if ($Uninstall) {
  foreach ($item in $keys) {
    $cmdKey = Join-Path $item.Path 'command'
    if (Test-Path $cmdKey) { Remove-Item -Path $cmdKey -Force }
    if (Test-Path $item.Path) { Remove-Item -Path $item.Path -Force }
  }
  Write-Host 'Integración con el menú contextual de Windows eliminada.'
  exit 0
}

if (-not (Test-Path -LiteralPath $ExePath)) {
  throw "No se encontró wmexplorer.exe en '$ExePath'. Compila primero con: npm run tauri:build"
}
$ExePath = (Resolve-Path -LiteralPath $ExePath).Path

foreach ($item in $keys) {
  $cmdKey = Join-Path $item.Path 'command'
  New-Item -Path $cmdKey -Force | Out-Null
  Set-Item -Path $item.Path -Value 'Abrir con wmexplorer'
  New-ItemProperty -Path $item.Path -Name 'Icon' -Value "$ExePath,0" -PropertyType String -Force | Out-Null
  Set-Item -Path $cmdKey -Value "`"$ExePath`" `"$($item.Arg)`""
}

Write-Host "Integración instalada para: $ExePath"
Write-Host 'Ahora puedes hacer clic derecho en una carpeta, una unidad o el fondo de una carpeta y elegir "Abrir con wmexplorer".'
Write-Host 'En Windows 11 puede aparecer dentro de "Mostrar más opciones".'
Write-Host 'Para quitarla: .\scripts\install-explorer-integration.ps1 -Uninstall'
