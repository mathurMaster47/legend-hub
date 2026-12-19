# Legend Hub installer for Windows (normal Command Prompt / PowerShell, no WSL).
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
if (-not (Get-Command rustc -ErrorAction SilentlyContinue)) {
    Write-Host "Installing Rust and Git with winget..."
    winget install --accept-source-agreements --accept-package-agreements -e --id Rustlang.Rustup
    winget install --accept-source-agreements --accept-package-agreements -e --id Git.Git
    $env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
}
rustc -O -C strip=symbols hub.rs -o "$env:USERPROFILE\hub.exe"
Write-Host "Installed. Run it with: $env:USERPROFILE\hub.exe"
