# Dot-source this file to set INCLUDE, LIB and PATH for Rust MSVC builds without a system Windows SDK.
$ErrorActionPreference = 'Stop'

$msvcCandidates = @(
  'D:\Program Files\Visual Studio\2022\VC\Tools\MSVC',
  'C:\Program Files\Visual Studio\2022\VC\Tools\MSVC',
  'C:\Program Files\Microsoft Visual Studio\2022\Enterprise\VC\Tools\MSVC',
  'C:\Program Files\Microsoft Visual Studio\2022\Professional\VC\Tools\MSVC',
  'C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Tools\MSVC',
  'C:\Program Files\Microsoft Visual Studio\2022\BuildTools\VC\Tools\MSVC',
  'C:\Program Files (x86)\Microsoft Visual Studio\2022\Enterprise\VC\Tools\MSVC',
  'C:\Program Files (x86)\Microsoft Visual Studio\2022\Professional\VC\Tools\MSVC',
  'C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Tools\MSVC'
)
$msvcRoot = $null
foreach ($base in $msvcCandidates) {
  if (Test-Path $base) {
    $candidate = Get-ChildItem $base -Directory | Sort-Object Name -Descending | Select-Object -First 1
    if ($candidate -and (Test-Path (Join-Path $candidate.FullName 'bin\Hostx64\x64\link.exe'))) {
      $msvcRoot = $candidate.FullName
      break
    }
  }
}
if (-not $msvcRoot) {
  throw 'MSVC build tools not found. Install Visual Studio Build Tools with C++ workload.'
}

$sdkInclude = $null
$sdkX64 = $null
$sdkBin = $null

# Prefer a standard installed Windows SDK if it has headers and libs.
$stdKits = @(
  'C:\Program Files (x86)\Windows Kits\10',
  'C:\Program Files\Windows Kits\10',
  'D:\Windows Kits\10'
)
foreach ($kits in $stdKits) {
  if ((Test-Path (Join-Path $kits 'Include')) -and (Test-Path (Join-Path $kits 'Lib'))) {
    $ver = Get-ChildItem (Join-Path $kits 'Include') -Directory | Sort-Object Name -Descending | Select-Object -First 1
    if ($ver) {
      $sdkInclude = $ver.FullName
      $sdkX64 = Join-Path $kits "Lib\$($ver.Name)"
      $binRoot = Join-Path $kits "bin\$($ver.Name)\x64"
      if (Test-Path $binRoot) { $sdkBin = $binRoot }
      break
    }
  }
}

if (-not $sdkInclude) {
  $localRoots = @(
    'D:\caches\winsdk',
    (Join-Path $env:LOCALAPPDATA 'wmexplorer\winsdk')
  )
  $localRoot = $null
  foreach ($r in $localRoots) {
    if (Test-Path (Join-Path $r 'microsoft.windows.sdk.cpp\c\Include')) {
      $localRoot = $r
      break
    }
  }
  if (-not $localRoot) {
    $setup = Join-Path $PSScriptRoot 'setup-winsdk.ps1'
    & $setup
    foreach ($r in $localRoots) {
      if (Test-Path (Join-Path $r 'microsoft.windows.sdk.cpp\c\Include')) {
        $localRoot = $r
        break
      }
    }
  }
  if (-not $localRoot) {
    throw 'Windows SDK NuGet packages not found and could not be downloaded.'
  }
  $cppRoot = Join-Path $localRoot 'microsoft.windows.sdk.cpp\c'
  $x64Root = Join-Path $localRoot 'microsoft.windows.sdk.cpp.x64\c'
  $ver = Get-ChildItem (Join-Path $cppRoot 'Include') -Directory | Sort-Object Name -Descending | Select-Object -First 1
  $sdkInclude = $ver.FullName
  $sdkX64 = $null
  $sdkBin = Join-Path $cppRoot "bin\$($ver.Name)\x64"

  $env:INCLUDE = @(
    (Join-Path $msvcRoot 'include'),
    (Join-Path $sdkInclude 'um'),
    (Join-Path $sdkInclude 'shared'),
    (Join-Path $sdkInclude 'ucrt'),
    (Join-Path $sdkInclude 'winrt'),
    (Join-Path $sdkInclude 'cppwinrt')
  ) -join ';'
  $env:LIB = @(
    (Join-Path $msvcRoot 'lib\x64'),
    (Join-Path $x64Root 'um\x64'),
    (Join-Path $x64Root 'ucrt\x64')
  ) -join ';'
} else {
  $env:INCLUDE = @(
    (Join-Path $msvcRoot 'include'),
    (Join-Path $sdkInclude 'um'),
    (Join-Path $sdkInclude 'shared'),
    (Join-Path $sdkInclude 'ucrt'),
    (Join-Path $sdkInclude 'winrt'),
    (Join-Path $sdkInclude 'cppwinrt')
  ) -join ';'
  $env:LIB = @(
    (Join-Path $msvcRoot 'lib\x64'),
    (Join-Path $sdkX64 'um\x64'),
    (Join-Path $sdkX64 'ucrt\x64')
  ) -join ';'
}

$pathParts = @((Join-Path $msvcRoot 'bin\Hostx64\x64'))
if ($sdkBin -and (Test-Path $sdkBin)) { $pathParts += $sdkBin }
$env:Path = ($pathParts -join ';') + ';' + $env:Path
