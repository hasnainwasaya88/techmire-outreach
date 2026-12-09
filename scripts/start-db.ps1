# Starts the project's own MariaDB on 127.0.0.1:3307, using XAMPP's MariaDB binaries.
# The data directory lives outside the repository so it is never committed.
param(
    [string]$DataDir = (Join-Path $PSScriptRoot "..\..\mariadb-techmire\data"),
    [string]$MariaDbBin = "C:\xampp\mysql\bin"
)

$DataDir = [IO.Path]::GetFullPath($DataDir)

if (-not (Test-Path (Join-Path $DataDir "mysql"))) {
    New-Item -ItemType Directory -Force $DataDir | Out-Null
    & (Join-Path $MariaDbBin "mysql_install_db.exe") "--datadir=$DataDir" --port=3307
}

$running = Get-CimInstance Win32_Process -Filter "Name = 'mysqld.exe'" |
    Where-Object { $_.CommandLine -like "*$DataDir*" }

if ($running) {
    Write-Host "MariaDB for Techmire Outreach is already running on 127.0.0.1:3307."
    return
}

Start-Process -FilePath (Join-Path $MariaDbBin "mysqld.exe") `
    -ArgumentList "--defaults-file=`"$DataDir\my.ini`"", "--bind-address=127.0.0.1", "--console" `
    -RedirectStandardError (Join-Path $DataDir "..\console.log") `
    -WindowStyle Hidden

Write-Host "Started MariaDB for Techmire Outreach on 127.0.0.1:3307."
