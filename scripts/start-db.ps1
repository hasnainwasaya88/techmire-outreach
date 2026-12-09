# Starts the project's own MariaDB 11.4 on 127.0.0.1:3308. The job queue needs SKIP LOCKED,
# which MariaDB only has from 10.6. The old 10.4 server (XAMPP binaries, data in
# ..\..\mariadb-techmire, port 3307) is kept untouched as a rollback.
# The data directory lives outside the repository so it is never committed.
param(
    [string]$DataDir = (Join-Path $PSScriptRoot "..\..\mariadb-techmire-11\data"),
    [string]$MariaDbBin = (Join-Path $PSScriptRoot "..\..\mariadb-11\mariadb-11.4.4-winx64\bin")
)

$DataDir = [IO.Path]::GetFullPath($DataDir)
$MariaDbBin = [IO.Path]::GetFullPath($MariaDbBin)

if (-not (Test-Path (Join-Path $DataDir "mysql"))) {
    New-Item -ItemType Directory -Force $DataDir | Out-Null
    & (Join-Path $MariaDbBin "mariadb-install-db.exe") "--datadir=$DataDir" --port=3308
}

$running = Get-CimInstance Win32_Process -Filter "Name = 'mariadbd.exe'" |
    Where-Object { $_.CommandLine -like "*$DataDir*" }

if ($running) {
    Write-Host "MariaDB for Techmire Outreach is already running on 127.0.0.1:3308."
    return
}

Start-Process -FilePath (Join-Path $MariaDbBin "mariadbd.exe") `
    -ArgumentList "--defaults-file=`"$DataDir\my.ini`"", "--bind-address=127.0.0.1", "--console" `
    -RedirectStandardError (Join-Path $DataDir "..\console.log") `
    -WindowStyle Hidden

Write-Host "Started MariaDB for Techmire Outreach on 127.0.0.1:3308."
