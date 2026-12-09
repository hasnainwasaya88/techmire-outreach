# Builds a new release while the current one keeps serving, then swaps it in.
# Downtime is the few seconds between stopping the old program and run-public.ps1 starting the new one.
$ErrorActionPreference = "Stop"
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
$runtime = Join-Path $root "runtime"
New-Item -ItemType Directory -Force $runtime | Out-Null

Push-Location $root
$env:CARGO_TARGET_DIR = Join-Path $root "target-build"
try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "Build failed; the running version was left alone." }
    npm run build
    if ($LASTEXITCODE -ne 0) { throw "Frontend build failed; the running version was left alone." }
} finally {
    Pop-Location
}

$next = Join-Path $runtime "techmire-outreach.next.exe"
$current = Join-Path $runtime "techmire-outreach.exe"
Copy-Item (Join-Path $root "target-build\release\techmire-outreach.exe") $next -Force

Get-Process techmire-outreach -ErrorAction SilentlyContinue |
    Where-Object { $_.Path -eq $current } |
    Stop-Process -Force
Start-Sleep 1
Move-Item $next $current -Force

Write-Host "Deployed. run-public.ps1 restarts the app, worker and scheduler within a few seconds."
