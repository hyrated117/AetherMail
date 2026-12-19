# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0

# Exercise the normal production build against Windows Credential Manager.
# Run on Windows after: cargo build -p aethermail-app --locked

$ErrorActionPreference = "Stop"

function Assert-True {
  param([bool]$Condition, [string]$Message)
  if (-not $Condition) {
    throw "Windows Credential Manager check failed: $Message"
  }
}

Assert-True ($env:OS -eq "Windows_NT") "this check must run on Windows"

$binary = "target\debug\aethermail.exe"
Assert-True (Test-Path -LiteralPath $binary -PathType Leaf) "normal build binary not found: $binary"

# The production app must not include the test-only file store feature.
$treeOutput = & cargo tree --locked -p aethermail-app --edges normal -e features
Assert-True ($LASTEXITCODE -eq 0) "cargo tree failed"
Assert-True (-not (($treeOutput -join "`n") -match 'feature "test-keys"')) "normal dependency tree contains aethermail-security feature test-keys"

$baseTemp = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { [System.IO.Path]::GetTempPath() }
$workdir = Join-Path $baseTemp ("aethermail-os-store-" + [System.Guid]::NewGuid().ToString("N"))
$dataDir = Join-Path $workdir "data"
$testKeyFile = Join-Path $workdir "ignored-test-key.json"
New-Item -ItemType Directory -Force -Path $dataDir | Out-Null
$env:AETHERMAIL_DATA_DIR = $dataDir
$env:AETHERMAIL_TEST_KEY_FILE = $testKeyFile

$message = @{
  id = "m1"
  account_id = "account-1"
  folder = "INBOX"
  remote_uid = "uid-1"
  subject = "Keyring check subject"
  sender = "sender@example.com"
  recipients = "recipient@example.com"
  body = "Keyring check body"
  received_at = "2026-12-19T10:00:00Z"
  is_read = $false
} | ConvertTo-Json -Compress
$message | & $binary storage add | Out-Null
Assert-True ($LASTEXITCODE -eq 0) "storage add failed"

$showOutput = & $binary storage show account-1 m1
Assert-True ($LASTEXITCODE -eq 0) "reopening encrypted storage in a new process failed"
$showText = $showOutput -join "`n"
Assert-True ($showText.Contains("Subject: Keyring check subject")) "reopened storage did not return the subject"
Assert-True ($showText.Contains("Keyring check body")) "reopened storage did not return the body"
Assert-True (-not (Test-Path -LiteralPath $testKeyFile)) "the normal build created the test key file"

Remove-Item -LiteralPath $workdir -Recurse -Force -ErrorAction SilentlyContinue
Write-Host "Windows Credential Manager check passed with the normal build."
