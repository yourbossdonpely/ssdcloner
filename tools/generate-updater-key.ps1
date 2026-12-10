<#
.SYNOPSIS
  Generate the Tauri updater signing keypair (one-time, per maintainer).
.DESCRIPTION
  Creates the private key OUTSIDE this repo (default: $HOME\.tauri\ssdcloner-updater.key).
  NEVER commit the private key. Put the printed PUBLIC key into
  app/src-tauri/tauri.conf.json -> plugins.updater.pubkey and set active:true.
  Store the private key + password in a password manager and in CI secrets
  TAURI_SIGNING_PRIVATE_KEY / TAURI_SIGNING_PRIVATE_KEY_PASSWORD.
  If the private key is lost, installed apps can never update again.
.NOTES
  Run from repo root:  powershell -File tools\generate-updater-key.ps1
#>
$ErrorActionPreference = 'Stop'
$keyPath = Join-Path $HOME '.tauri\ssdcloner-updater.key'
New-Item -ItemType Directory -Force (Split-Path $keyPath) | Out-Null
if (Test-Path $keyPath) { throw "Key already exists at $keyPath — refusing to overwrite it." }

Push-Location (Join-Path $PSScriptRoot '..\app')
try {
    # Interactive: tauri signer will prompt for an optional password.
    npx --yes @tauri-apps/cli@^2 signer generate -w $keyPath
} finally { Pop-Location }

Write-Host ""
Write-Host "NEXT STEPS:"
Write-Host "1. Copy the printed public key into app/src-tauri/tauri.conf.json (plugins.updater.pubkey), set active=true."
Write-Host "2. Back up $keyPath + its password somewhere safe (password manager). NEVER commit it."
Write-Host "3. In CI set TAURI_SIGNING_PRIVATE_KEY / TAURI_SIGNING_PRIVATE_KEY_PASSWORD."
