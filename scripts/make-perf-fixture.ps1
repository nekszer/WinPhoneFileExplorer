param(
  [string]$Path = (Join-Path $env:TEMP 'wmexplorer-perf'),
  [int]$Count = 10000,
  [int]$Folders = 50
)

$ErrorActionPreference = 'Stop'
$start = Get-Date
New-Item -ItemType Directory -Force -Path $Path | Out-Null

$exts = @('txt', 'jpg', 'mp4', 'pdf', 'zip', 'bin')
$bytes = [byte[]]::new(64)
for ($i = 0; $i -lt $bytes.Length; $i++) { $bytes[$i] = [byte]($i % 251) }

for ($f = 1; $f -le $Folders; $f++) {
  $dir = Join-Path $Path ('carpeta_{0:D3}' -f $f)
  [System.IO.Directory]::CreateDirectory($dir) | Out-Null
}

$len = $Count.ToString().Length
for ($i = 1; $i -le $Count; $i++) {
  $ext = $exts[$i % $exts.Length]
  $name = 'archivo_{0}.{1}' -f $i.ToString("D$len"), $ext
  [System.IO.File]::WriteAllBytes((Join-Path $Path $name), $bytes)
}

$elapsed = (Get-Date) - $start
Write-Host ("Fixture creado en {0}: {1} archivos, {2} carpetas, {3:N1} s" -f $Path, $Count, $Folders, $elapsed.TotalSeconds)
