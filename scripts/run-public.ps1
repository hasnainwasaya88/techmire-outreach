# Keeps Techmire Outreach reachable from the internet through ngrok. Watches each piece on its
# own and restarts whichever stops: the database, the web app, the queue worker (background
# jobs such as email verification), the scheduler and the ngrok tunnel.
# The app runs from a copy in runtime\ so `cargo build` never touches the running program;
# scripts\deploy.ps1 swaps a new build in with a few seconds' downtime.
param(
    [string]$Domain = "exert-hardwood-finite.ngrok-free.dev",
    [int]$Port = 8000
)

$ErrorActionPreference = "Continue"
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
$logs = Join-Path $root "storage\logs"
$runtime = Join-Path $root "runtime"
$app = Join-Path $runtime "techmire-outreach.exe"
$ngrok = Join-Path $env:LOCALAPPDATA "Microsoft\WinGet\Links\ngrok.exe"
# The ngrok authtoken lives outside AppData: a config written from inside a packaged app (such
# as the Claude desktop app) lands in that app's private copy of AppData, which ngrok started
# at logon can't see. Kept outside the repository, never committed.
$ngrokConfig = Join-Path (Split-Path $root) "ngrok\ngrok.yml"
New-Item -ItemType Directory -Force $logs, $runtime | Out-Null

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

function Test-Running($process) {
    $process -and -not $process.HasExited
}

function Start-Piece($name, $file, $arguments) {
    Write-Log "starting $name"
    Start-Process $file -ArgumentList $arguments -WorkingDirectory $root -WindowStyle Hidden -PassThru `
        -RedirectStandardOutput (Join-Path $logs "$name.out.log") -RedirectStandardError (Join-Path $logs "$name.err.log")
}

$queueReady = $true
$web = $null
$worker = $null
$tunnel = $null
$lastSchedule = [datetime]::MinValue

while ($true) {
    if (-not (Test-Port 3308)) {
        Write-Log "database not reachable; starting it"
        & (Join-Path $PSScriptRoot "start-db.ps1") | Out-Null
        Start-Sleep 5
    }

    if (-not (Test-Path $app)) {
        $built = @("target-build\release", "target\release") |
            ForEach-Object { Join-Path $root "$_\techmire-outreach.exe" } |
            Where-Object { Test-Path $_ } |
            Select-Object -First 1
        if ($built) { Copy-Item $built $app }
    }

    if (Test-Path $app) {
        if (-not (Test-Running $web) -and -not (Test-Port $Port)) {
            $web = Start-Piece "app" $app @("serve")
        }
        # The database queue needs SKIP LOCKED (MariaDB 10.6+); set $queueReady to $false on an older server.
        if (-not (Test-Running $worker) -and $queueReady) {
            $worker = Start-Piece "worker" $app @("queue:work", "--concurrency=4")
        }
        if ((Get-Date) - $lastSchedule -ge [timespan]::FromMinutes(1)) {
            $lastSchedule = Get-Date
            Start-Process $app -ArgumentList "schedule:run" -WorkingDirectory $root -WindowStyle Hidden | Out-Null
        }
    }

    if (-not (Test-Running $tunnel)) {
        Write-Log "starting ngrok tunnel https://$Domain"
        $ngrokArguments = @("http", "--url=https://$Domain", "$Port", "--log", "stdout")
        if (Test-Path $ngrokConfig) { $ngrokArguments += @("--config", "`"$ngrokConfig`"") }
        $tunnel = Start-Process $ngrok -ArgumentList $ngrokArguments `
            -WindowStyle Hidden -PassThru -RedirectStandardOutput (Join-Path $logs "ngrok.log")
    }

    Start-Sleep 3
}
