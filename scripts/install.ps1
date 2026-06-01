# Install neuralink.exe to a directory on PATH (Windows).
param(
    [string]$InstallDir = "$env:LOCALAPPDATA\Programs\neuralink"
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$Exe = Join-Path $Root "target\release\neuralink.exe"

if (-not (Test-Path $Exe)) {
    Write-Host "Building release binary..."
    Push-Location $Root
    cargo build --release -p neuralink-terminal
    Pop-Location
}

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
Copy-Item $Exe (Join-Path $InstallDir "neuralink.exe") -Force

$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
if ($userPath -notlike "*$InstallDir*") {
    [Environment]::SetEnvironmentVariable("Path", "$userPath;$InstallDir", "User")
    Write-Host "Added $InstallDir to user PATH (restart terminal)."
}

Write-Host "Installed: $(Join-Path $InstallDir 'neuralink.exe')"
Write-Host "Run: neuralink"
