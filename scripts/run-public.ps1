# Keeps Techmire Outreach reachable from the internet through ngrok:
# the database, the app (release build) and the ngrok tunnel, restarting any of them that stops.
# Started at logon by the shortcut that install-autostart.ps1 creates; safe to run by hand too.
param(
    [string]$Domain = "exert-hardwood-finite.ngrok-free.dev",
    [int]$Port = 8000
)

$ErrorActionPreference = "Continue"
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
$logs = Join-Path $root "storage\logs"
New-Item -ItemType Directory -Force $logs | Out-Null
$app = @("target\release", "target-test\debug") |
    ForEach-Object { Join-Path $root "$_\techmire-outreach.exe" } |
    Where-Object { Test-Path $_ } |
    Select-Object -First 1
$ngrok = Join-Path $env:LOCALAPPDATA "Microsoft\WinGet\Links\ngrok.exe"

# One supervisor at a time.
$mutex = New-Object System.Threading.Mutex($false, "Global\TechmireOutreachPublic")
if (-not $mutex.WaitOne(0)) { Write-Host "Already running."; return }

function Write-Log($message) {
    "$(Get-Date -Format s) $message" | Add-Content (Join-Path $logs "public.log")
}

function Test-Port($port) {
    $client = New-Object Net.Sockets.TcpClient
    try { $client.Connect("127.0.0.1", $port); $true } catch { $false } finally { $client.Dispose() }
}

$appProcess = $null
$tunnel = $null

while ($true) {
    if (-not (Test-Port 3307)) {
        Write-Log "database not reachable; starting it"
        & (Join-Path $PSScriptRoot "start-db.ps1") | Out-Null
        Start-Sleep 5
    }

    if ((-not $appProcess -or $appProcess.HasExited) -and -not (Test-Port $Port)) {
        $app = @("target\release", "target-test\debug") |
            ForEach-Object { Join-Path $root "$_\techmire-outreach.exe" } |
            Where-Object { Test-Path $_ } |
            Select-Object -First 1
        Write-Log "starting app $app"
        $appProcess = Start-Process $app -ArgumentList "serve" -WorkingDirectory $root -WindowStyle Hidden -PassThru `
            -RedirectStandardOutput (Join-Path $logs "app.out.log") -RedirectStandardError (Join-Path $logs "app.err.log")
    }

    if (-not $tunnel -or $tunnel.HasExited) {
        Write-Log "starting ngrok tunnel https://$Domain"
        $tunnel = Start-Process $ngrok -ArgumentList "http", "--url=https://$Domain", "$Port", "--log", "stdout" `
            -WindowStyle Hidden -PassThru -RedirectStandardOutput (Join-Path $logs "ngrok.log")
    }

    Start-Sleep 15
}
