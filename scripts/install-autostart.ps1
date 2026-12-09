# Starts run-public.ps1 hidden at every logon, via a shortcut in the user's Startup folder.
# To remove it, delete "Techmire Outreach.lnk" from the Startup folder (shell:startup).
$target = Join-Path $PSScriptRoot "run-public.ps1"
$link = Join-Path ([Environment]::GetFolderPath("Startup")) "Techmire Outreach.lnk"

$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($link)
$shortcut.TargetPath = "powershell.exe"
$shortcut.Arguments = "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$target`""
$shortcut.WorkingDirectory = Split-Path $PSScriptRoot
$shortcut.WindowStyle = 7
$shortcut.Save()

Write-Host "Autostart installed: $link"
