$ErrorActionPreference = 'Stop'
& (Join-Path $PSScriptRoot 'winsdk-env.ps1')
Set-Location (Split-Path $PSScriptRoot -Parent)

function Run-Step([string]$Name, [scriptblock]$Action) {
  Write-Host "==> $Name"
  & $Action
  if ($LASTEXITCODE -ne 0) { throw "Step failed: $Name" }
}

Run-Step 'npm run check' { npm run check }
Run-Step 'npm run test' { npm run test }
Run-Step 'npm run build' { npm run build }
Run-Step 'cargo fmt --check' { cargo fmt --all -- --check }
Run-Step 'cargo clippy' { cargo clippy --workspace --all-targets -- -D warnings }
Run-Step 'cargo test' { cargo test --workspace }
Write-Host 'All checks passed.'
