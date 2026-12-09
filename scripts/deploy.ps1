# Builds a new release while the current one keeps serving, then swaps it in.
# Downtime is the few seconds between stopping the old program and run-public.ps1 starting the new one.
# Native tools write progress to stderr, so failures are detected by exit code.
$ErrorActionPreference = "Continue"
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
$runtime = Join-Path $root "runtime"
New-Item -ItemType Directory -Force $runtime | Out-Null

Push-Location $root
$env:CARGO_TARGET_DIR = Join-Path $root "target-build"
$env:CARGO_INCREMENTAL = "1"
try {
    $started = Get-Date
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "Build failed; the running version was left alone." }

    # Only rebuild the frontend when something under resources/ changed since the last build.
    $manifest = Get-Item (Join-Path $root "public\build\manifest.json") -ErrorAction SilentlyContinue
    $changed = Get-ChildItem (Join-Path $root "resources") -Recurse -File |
        Where-Object { -not $manifest -or $_.LastWriteTime -gt $manifest.LastWriteTime } |
        Select-Object -First 1
    if ($changed) {
        npm run build
        if ($LASTEXITCODE -ne 0) { throw "Frontend build failed; the running version was left alone." }
    }
    Write-Host "Built in $([int]((Get-Date) - $started).TotalSeconds) seconds."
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

# Apply any new migrations before the watchdog starts the new version.
& $current migrate --force 2>&1 | ForEach-Object { "$_" } | Write-Host

Write-Host "Deployed. run-public.ps1 restarts the app, worker and scheduler within a few seconds."
