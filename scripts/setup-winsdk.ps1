param(
  [string]$BaseDir = ''
)

$ErrorActionPreference = 'Stop'
if (-not $BaseDir) {
  if (Test-Path 'D:\') { $BaseDir = 'D:\caches\winsdk' }
  else { $BaseDir = Join-Path $env:LOCALAPPDATA 'wmexplorer\winsdk' }
}
New-Item -ItemType Directory -Force -Path $BaseDir | Out-Null

$version = '10.0.26100.9457'
$packages = @('microsoft.windows.sdk.cpp', 'microsoft.windows.sdk.cpp.x64')

foreach ($pkg in $packages) {
  $dir = Join-Path $BaseDir $pkg
  $marker = if ($pkg -eq 'microsoft.windows.sdk.cpp') {
    Get-ChildItem (Join-Path $dir 'c\Include') -Directory -ErrorAction SilentlyContinue
  } else {
    Get-ChildItem (Join-Path $dir 'c\um') -Directory -ErrorAction SilentlyContinue
  }
  if ($marker) {
    Write-Host "Already downloaded: $pkg"
    continue
  }
  $url = "https://api.nuget.org/v3-flatcontainer/$pkg/$version/$pkg.$version.nupkg"
  $out = Join-Path $BaseDir "$pkg.$version.nupkg"
  if (-not (Test-Path $out)) {
    Write-Host "Downloading $pkg $version..."
    Invoke-WebRequest -UseBasicParsing $url -OutFile $out -TimeoutSec 300
  }
  Write-Host "Extracting $pkg..."
  Expand-Archive -Path $out -DestinationPath $dir -Force
}
Write-Host "Windows SDK NuGet packages ready at $BaseDir"
