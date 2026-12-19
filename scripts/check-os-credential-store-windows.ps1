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

function Assert-MessageOutput {
  param([string[]]$Output, [string]$Label)
  $text = $Output -join "`n"
  Assert-True ($text.Contains("Subject: Keyring check subject")) "$Label did not return the subject"
  Assert-True ($text.Contains("Keyring check body")) "$Label did not return the body"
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

$message = '{"id":"m1","account_id":"account-1","folder":"INBOX","remote_uid":"uid-1","subject":"Keyring check subject","sender":"sender@example.com","recipients":"recipient@example.com","body":"Keyring check body","received_at":"2026-12-19T10:00:00Z","is_read":false}'
$message | & $binary storage add | Out-Null
Assert-True ($LASTEXITCODE -eq 0) "storage add failed"

$showOutput = & $binary storage show account-1 m1
Assert-True ($LASTEXITCODE -eq 0) "reopening encrypted storage in a new process failed"
Assert-MessageOutput $showOutput "reopened storage"

# Windows Credential Manager has no per-entry lock state and no safe
# non-interactive deny switch for CI, so only the missing-key path runs here.
$missingDir = Join-Path $workdir "missing-key"
New-Item -ItemType Directory -Force -Path $missingDir | Out-Null
Copy-Item -Path (Join-Path $dataDir "aethermail.sqlite*") -Destination $missingDir
$copySourceHash = (Get-FileHash -LiteralPath (Join-Path $dataDir "aethermail.sqlite") -Algorithm SHA256).Hash
$missingKeyId = "v1:" + [System.Guid]::NewGuid().ToString("N")
[System.IO.File]::WriteAllText((Join-Path $missingDir "storage.key-id"), $missingKeyId)

$env:AETHERMAIL_DATA_DIR = $missingDir
$ErrorActionPreference = "Continue"
try {
  for ($attempt = 1; $attempt -le 2; $attempt++) {
    $output = & $binary status 2>&1
    Assert-True ($LASTEXITCODE -ne 0) "missing key attempt ${attempt}: startup succeeded"
    $text = ($output | Out-String).Trim()
    Assert-True ($text -eq "aethermail: database key is missing; restore the key or a backup") "missing key attempt ${attempt}: unexpected error: $text"
  }
} finally {
  $ErrorActionPreference = "Stop"
  $env:AETHERMAIL_DATA_DIR = $dataDir
}

Assert-True ([System.IO.File]::ReadAllText((Join-Path $missingDir "storage.key-id")) -eq $missingKeyId) "missing key check replaced the key identifier"
$missingHash = (Get-FileHash -LiteralPath (Join-Path $missingDir "aethermail.sqlite") -Algorithm SHA256).Hash
Assert-True ($missingHash -eq $copySourceHash) "missing key check changed the database"

# The original key and encrypted message must still work after the failure.
$finalOutput = & $binary storage show account-1 m1
Assert-True ($LASTEXITCODE -eq 0) "reopening encrypted storage after fail-closed check failed"
Assert-MessageOutput $finalOutput "final reopen"
Assert-True (-not (Test-Path -LiteralPath $testKeyFile)) "the normal build created the test key file"

Remove-Item -LiteralPath $workdir -Recurse -Force -ErrorAction SilentlyContinue
Write-Host "Windows Credential Manager check passed with the normal build."
