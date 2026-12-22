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

function Assert-StartupFailure {
  param([object[]]$Output, [string[]]$Allowed, [string]$Label)
  $text = ($Output | Out-String).Trim()
  $lines = @($text -split '\r?\n' | Where-Object { $_.Trim().Length -gt 0 })
  Assert-True ($lines.Count -ge 1) "${Label}: no error output"
  $startupLog = '^\d{4}-\d{2}-\d{2}T[0-9:.]+Z\s+INFO application started event="app_started" mode="standard" locale="en" messages=5$'
  for ($index = 0; $index -lt ($lines.Count - 1); $index++) {
    Assert-True ($lines[$index] -match $startupLog) "${Label}: unexpected error output: $text"
  }
  Assert-True ($Allowed -contains $lines[-1]) "${Label}: unexpected error: $($lines[-1])"
}

Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;

public static class AetherMailCredentialCheck
{
    private const uint CredTypeGeneric = 1;
    private const uint CredPersistLocalMachine = 2;
    private const int ErrorNotFound = 1168;

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct CREDENTIAL
    {
        public uint Flags;
        public uint Type;
        [MarshalAs(UnmanagedType.LPWStr)]
        public string TargetName;
        [MarshalAs(UnmanagedType.LPWStr)]
        public string Comment;
        public System.Runtime.InteropServices.ComTypes.FILETIME LastWritten;
        public uint CredentialBlobSize;
        public IntPtr CredentialBlob;
        public uint Persist;
        public uint AttributeCount;
        public IntPtr Attributes;
        [MarshalAs(UnmanagedType.LPWStr)]
        public string TargetAlias;
        [MarshalAs(UnmanagedType.LPWStr)]
        public string UserName;
    }

    [DllImport("advapi32.dll", EntryPoint = "CredWriteW", CharSet = CharSet.Unicode, SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool CredWrite(ref CREDENTIAL credential, uint flags);

    [DllImport("advapi32.dll", EntryPoint = "CredReadW", CharSet = CharSet.Unicode, SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool CredRead(string targetName, uint type, uint flags, out IntPtr credential);

    [DllImport("advapi32.dll", EntryPoint = "CredDeleteW", CharSet = CharSet.Unicode, SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool CredDelete(string targetName, uint type, uint flags);

    [DllImport("advapi32.dll", SetLastError = true)]
    private static extern void CredFree(IntPtr buffer);

    public static void WriteCorruptGeneric(string targetName)
    {
        byte[] blob = new byte[] { 0xFF };
        IntPtr blobPointer = Marshal.AllocHGlobal(blob.Length);
        try
        {
            Marshal.Copy(blob, 0, blobPointer, blob.Length);
            CREDENTIAL credential = new CREDENTIAL();
            credential.Flags = 0;
            credential.Type = CredTypeGeneric;
            credential.TargetName = targetName;
            credential.Comment = "";
            credential.CredentialBlobSize = (uint)blob.Length;
            credential.CredentialBlob = blobPointer;
            credential.Persist = CredPersistLocalMachine;
            credential.AttributeCount = 0;
            credential.Attributes = IntPtr.Zero;
            credential.TargetAlias = "";
            credential.UserName = "";
            if (!CredWrite(ref credential, 0))
            {
                throw new Win32Exception(Marshal.GetLastWin32Error());
            }
        }
        finally
        {
            Marshal.FreeHGlobal(blobPointer);
        }
    }

    public static byte[] ReadGenericBlob(string targetName)
    {
        IntPtr credentialPointer;
        if (!CredRead(targetName, CredTypeGeneric, 0, out credentialPointer))
        {
            throw new Win32Exception(Marshal.GetLastWin32Error());
        }
        try
        {
            CREDENTIAL credential = (CREDENTIAL)Marshal.PtrToStructure(
                credentialPointer,
                typeof(CREDENTIAL)
            );
            byte[] blob = new byte[(int)credential.CredentialBlobSize];
            if (blob.Length > 0)
            {
                Marshal.Copy(credential.CredentialBlob, blob, 0, blob.Length);
            }
            return blob;
        }
        finally
        {
            CredFree(credentialPointer);
        }
    }

    public static void DeleteGeneric(string targetName)
    {
        if (!CredDelete(targetName, CredTypeGeneric, 0))
        {
            int error = Marshal.GetLastWin32Error();
            if (error != ErrorNotFound)
            {
                throw new Win32Exception(error);
            }
        }
    }

    public static bool HasGeneric(string targetName)
    {
        IntPtr credentialPointer;
        if (CredRead(targetName, CredTypeGeneric, 0, out credentialPointer))
        {
            CredFree(credentialPointer);
            return true;
        }
        int error = Marshal.GetLastWin32Error();
        if (error == ErrorNotFound)
        {
            return false;
        }
        throw new Win32Exception(error);
    }
}
'@

function Start-CrashingCommand {
  param([string]$Dir, [string[]]$Arguments, [string]$CrashPoint)
  $marker = Join-Path $Dir ".crash-marker"
  Remove-Item -LiteralPath $marker -Force -ErrorAction SilentlyContinue
  $previousDir = $env:AETHERMAIL_DATA_DIR
  $previousCrash = $env:AETHERMAIL_CRASH_POINT
  try {
    $env:AETHERMAIL_DATA_DIR = $Dir
    $env:AETHERMAIL_CRASH_POINT = $CrashPoint
    $process = Start-Process -FilePath (Resolve-Path -LiteralPath $binary).Path -ArgumentList $Arguments -PassThru -WindowStyle Hidden
  } finally {
    $env:AETHERMAIL_DATA_DIR = $previousDir
    $env:AETHERMAIL_CRASH_POINT = $previousCrash
  }
  return [pscustomobject]@{ Process = $process; Marker = $marker }
}

function Wait-CrashMarker {
  param([string]$Marker, [int]$TimeoutSeconds = 60)
  $deadline = [DateTime]::UtcNow.AddSeconds($TimeoutSeconds)
  while (-not (Test-Path -LiteralPath $Marker)) {
    Assert-True ([DateTime]::UtcNow -lt $deadline) "the crashing process did not reach its crash point"
    Start-Sleep -Milliseconds 100
  }
}

function Stop-CrashingCommand {
  param([object]$Crash)
  $process = $Crash.Process
  try {
    if (-not $process.HasExited) {
      $process.Kill()
    }
    $process.WaitForExit()
    Assert-True ($process.HasExited) "the crashing process did not exit"
  } finally {
    Remove-Item -LiteralPath ($Crash.Marker) -Force -ErrorAction SilentlyContinue
  }
}

function Get-KeySecretPrefix {
  param([string]$Dir)
  $keyId = [System.IO.File]::ReadAllText((Join-Path $Dir "storage.key-id"))
  Assert-True ($keyId.StartsWith("v1:")) "unexpected key identifier format in $Dir"
  return "storage.sqlite." + $keyId.Substring(3)
}

function Remove-TestKeyEntries {
  param([string]$Dir)
  if ([string]::IsNullOrEmpty($Dir)) { return }
  $keyIdPath = Join-Path $Dir "storage.key-id"
  if (-not (Test-Path -LiteralPath $keyIdPath -PathType Leaf)) { return }
  $keyId = [System.IO.File]::ReadAllText($keyIdPath)
  if (-not $keyId.StartsWith("v1:")) { return }
  $prefix = "storage.sqlite." + $keyId.Substring(3)
  foreach ($suffix in @("key", "pending-key")) {
    try {
      [AetherMailCredentialCheck]::DeleteGeneric("$prefix.$suffix.AetherMail AI")
    } catch {
    }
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
$migrationDir = $null
$crashMigrateDir = $null

try {
  $message = '{"id":"m1","account_id":"account-1","folder":"INBOX","remote_uid":"uid-1","subject":"Keyring check subject","sender":"sender@example.com","recipients":"recipient@example.com","body":"Keyring check body","received_at":"2026-12-19T10:00:00Z","is_read":false}'
  $message | & $binary storage add | Out-Null
  Assert-True ($LASTEXITCODE -eq 0) "storage add failed"

  $showOutput = & $binary storage show account-1 m1
  Assert-True ($LASTEXITCODE -eq 0) "reopening encrypted storage in a new process failed"
  Assert-MessageOutput $showOutput "reopened storage"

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
      Assert-StartupFailure $output @("aethermail: database key is missing; restore the key or a backup") "missing key attempt ${attempt}"
    }
  } finally {
    $ErrorActionPreference = "Stop"
    $env:AETHERMAIL_DATA_DIR = $dataDir
  }

  Assert-True ([System.IO.File]::ReadAllText((Join-Path $missingDir "storage.key-id")) -eq $missingKeyId) "missing key check replaced the key identifier"
  $missingHash = (Get-FileHash -LiteralPath (Join-Path $missingDir "aethermail.sqlite") -Algorithm SHA256).Hash
  Assert-True ($missingHash -eq $copySourceHash) "missing key check changed the database"

  # An unusable credential entry must stop startup and must not replace the
  # existing key. Write a malformed generic credential for a temporary key
  # identifier so Windows Credential Manager cannot decode the key value.
  $unusableDir = Join-Path $workdir "unusable-key"
  New-Item -ItemType Directory -Force -Path $unusableDir | Out-Null
  Copy-Item -Path (Join-Path $dataDir "aethermail.sqlite*") -Destination $unusableDir
  $unusableId = [System.Guid]::NewGuid().ToString("N")
  $unusableKeyId = "v1:" + $unusableId
  [System.IO.File]::WriteAllText((Join-Path $unusableDir "storage.key-id"), $unusableKeyId)
  $unusableTarget = "storage.sqlite.$unusableId.key.AetherMail AI"
  [AetherMailCredentialCheck]::WriteCorruptGeneric($unusableTarget)
  try {
    $env:AETHERMAIL_DATA_DIR = $unusableDir
    $ErrorActionPreference = "Continue"
    try {
      for ($attempt = 1; $attempt -le 2; $attempt++) {
        $output = & $binary status 2>&1
        Assert-True ($LASTEXITCODE -ne 0) "unusable key attempt ${attempt}: startup succeeded"
        $allowed = @(
          "aethermail: operating system denied access to the credential store",
          "aethermail: operating system credential store failed"
        )
        Assert-StartupFailure $output $allowed "unusable key attempt ${attempt}"
      }
    } finally {
      $ErrorActionPreference = "Stop"
      $env:AETHERMAIL_DATA_DIR = $dataDir
    }

    Assert-True ([System.IO.File]::ReadAllText((Join-Path $unusableDir "storage.key-id")) -eq $unusableKeyId) "unusable key check replaced the key identifier"
    $unusableHash = (Get-FileHash -LiteralPath (Join-Path $unusableDir "aethermail.sqlite") -Algorithm SHA256).Hash
    Assert-True ($unusableHash -eq $copySourceHash) "unusable key check changed the database"
    $remaining = [AetherMailCredentialCheck]::ReadGenericBlob($unusableTarget)
    Assert-True ($remaining.Length -eq 1 -and $remaining[0] -eq 0xFF) "unusable key check replaced the malformed credential"
  } finally {
    [AetherMailCredentialCheck]::DeleteGeneric($unusableTarget)
  }

  # Exercise key backup, check and rotation against real Credential Manager.
  $phraseOutput = & $binary storage key backup-phrase
  Assert-True ($LASTEXITCODE -eq 0) "backup-phrase failed"
  $phraseLine = ($phraseOutput -join "`n") -split "`r?`n" | Where-Object { ($_ -split '\s+').Count -eq 24 } | Select-Object -First 1
  Assert-True ($null -ne $phraseLine -and $phraseLine.Trim().Length -gt 0) "backup-phrase did not print 24 words"
  [System.IO.File]::WriteAllText((Join-Path $workdir "recovery-phrase.txt"), $phraseLine)

  $checkPhraseOutput = $phraseLine | & $binary storage key check-phrase
  Assert-True ($LASTEXITCODE -eq 0) "check-phrase failed"
  $checkPhraseText = ($checkPhraseOutput -join "`n")
  Assert-True ($checkPhraseText.Contains("Recovery phrase matches the active database key.")) "check-phrase did not report a match"

  "native-check-passphrase" | & $binary storage key backup-file --output (Join-Path $workdir "backup.aeb") | Out-Null
  Assert-True ($LASTEXITCODE -eq 0) "backup-file failed"
  Assert-True (Test-Path -LiteralPath (Join-Path $workdir "backup.aeb")) "backup-file did not create the file"

  $checkFileOutput = "native-check-passphrase" | & $binary storage key check-file --input (Join-Path $workdir "backup.aeb")
  Assert-True ($LASTEXITCODE -eq 0) "check-file failed"
  $checkFileText = ($checkFileOutput -join "`n")
  Assert-True ($checkFileText.Contains("Backup file matches the active database key.")) "check-file did not report a match"

  & $binary storage key rotate --confirm | Out-Null
  Assert-True ($LASTEXITCODE -eq 0) "rotate failed"
  $rotatedOutput = & $binary storage show account-1 m1
  Assert-True ($LASTEXITCODE -eq 0) "reopening encrypted storage after rotation failed"
  Assert-MessageOutput $rotatedOutput "rotated reopen"

  # Old backups must stop matching after rotation.
  $ErrorActionPreference = "Continue"
  try {
    $oldPhraseCheck = $phraseLine | & $binary storage key check-phrase 2>&1
    Assert-True ($LASTEXITCODE -ne 0) "old recovery phrase still matched after rotation"
    Assert-StartupFailure $oldPhraseCheck @("aethermail: backup key does not match the active database key") "old recovery phrase after rotation"
    $oldFileCheck = "native-check-passphrase" | & $binary storage key check-file --input (Join-Path $workdir "backup.aeb") 2>&1
    Assert-True ($LASTEXITCODE -ne 0) "old backup file still matched after rotation"
    Assert-StartupFailure $oldFileCheck @("aethermail: backup key does not match the active database key") "old backup file after rotation"
  } finally {
    $ErrorActionPreference = "Stop"
  }

  # Make fresh backups for the real recovery checks against Credential Manager.
  $rotatedPhraseOutput = & $binary storage key backup-phrase
  Assert-True ($LASTEXITCODE -eq 0) "backup-phrase after rotation failed"
  $rotatedPhraseLine = ($rotatedPhraseOutput -join "`n") -split "`r?`n" | Where-Object { ($_ -split '\s+').Count -eq 24 } | Select-Object -First 1
  Assert-True ($null -ne $rotatedPhraseLine -and $rotatedPhraseLine.Trim().Length -gt 0) "backup-phrase after rotation did not print 24 words"
  "native-recovery-passphrase" | & $binary storage key backup-file --output (Join-Path $workdir "recovery-backup.aeb") | Out-Null
  Assert-True ($LASTEXITCODE -eq 0) "backup-file after rotation failed"
  Assert-True (Test-Path -LiteralPath (Join-Path $workdir "recovery-backup.aeb")) "backup-file after rotation did not create the file"

  # Real key recovery: delete the active credential, restore from the phrase,
  # then delete it again and restore from the file in safe mode.
  $activePrefix = Get-KeySecretPrefix $dataDir
  $activeTarget = "$activePrefix.key.AetherMail AI"
  Assert-True ([AetherMailCredentialCheck]::HasGeneric($activeTarget)) "active credential entry is missing before recovery test"
  [AetherMailCredentialCheck]::DeleteGeneric($activeTarget)
  $ErrorActionPreference = "Continue"
  try {
    $missingOutput = & $binary status 2>&1
    Assert-True ($LASTEXITCODE -ne 0) "missing key before phrase recovery: startup succeeded"
    Assert-StartupFailure $missingOutput @("aethermail: database key is missing; restore the key or a backup") "missing key before phrase recovery"
  } finally {
    $ErrorActionPreference = "Stop"
  }
  $recoverPhraseOutput = $rotatedPhraseLine | & $binary storage key recover-phrase
  Assert-True ($LASTEXITCODE -eq 0) "recover-phrase failed: $($recoverPhraseOutput -join ' ')"
  Assert-True ((($recoverPhraseOutput -join "`n").Contains("Restored database key from recovery phrase."))) "recover-phrase did not report success"
  $phraseRecoveredOutput = & $binary storage show account-1 m1
  Assert-True ($LASTEXITCODE -eq 0) "reopening storage after phrase recovery failed"
  Assert-MessageOutput $phraseRecoveredOutput "phrase recovery reopen"

  Assert-True ([AetherMailCredentialCheck]::HasGeneric($activeTarget)) "recover-phrase did not restore the credential entry"
  [AetherMailCredentialCheck]::DeleteGeneric($activeTarget)
  $ErrorActionPreference = "Continue"
  try {
    $missingOutput = & $binary status 2>&1
    Assert-True ($LASTEXITCODE -ne 0) "missing key before file recovery: startup succeeded"
    Assert-StartupFailure $missingOutput @("aethermail: database key is missing; restore the key or a backup") "missing key before file recovery"
  } finally {
    $ErrorActionPreference = "Stop"
  }
  $recoverFileOutput = "native-recovery-passphrase" | & $binary --safe-mode storage key recover-file --input (Join-Path $workdir "recovery-backup.aeb")
  Assert-True ($LASTEXITCODE -eq 0) "safe-mode recover-file failed: $($recoverFileOutput -join ' ')"
  Assert-True ((($recoverFileOutput -join "`n").Contains("Restored database key from backup file."))) "recover-file did not report success"
  $fileRecoveredOutput = & $binary storage show account-1 m1
  Assert-True ($LASTEXITCODE -eq 0) "reopening storage after file recovery failed"
  Assert-MessageOutput $fileRecoveredOutput "file recovery reopen"

  # Crash recovery for key rotation on the real Credential Manager. The debug
  # normal build contains the test-only crash hook, and the production feature
  # test-keys stays off.
  $pendingTarget = "$activePrefix.pending-key.AetherMail AI"
  $rotationCrash = Start-CrashingCommand -Dir $dataDir -Arguments @("storage", "key", "rotate", "--confirm") -CrashPoint "AfterRenameTempToActive"
  Wait-CrashMarker ($rotationCrash.Marker)
  Stop-CrashingCommand $rotationCrash
  Assert-True (Test-Path -LiteralPath (Join-Path $dataDir "aethermail.sqlite") -PathType Leaf) "crash rotation left no active database"
  Assert-True (Test-Path -LiteralPath (Join-Path $dataDir "aethermail.sqlite.rotation-old") -PathType Leaf) "crash rotation did not leave the old database"
  Assert-True (-not (Test-Path -LiteralPath (Join-Path $dataDir "aethermail.sqlite.rotation-tmp"))) "crash rotation left the temporary database"
  Assert-True ([AetherMailCredentialCheck]::HasGeneric($pendingTarget)) "crash rotation left no pending credential entry"
  $statusAfterCrashRotation = & $binary status 2>&1
  Assert-True ($LASTEXITCODE -eq 0) "status after crash rotation did not recover: $($statusAfterCrashRotation -join ' ')"
  Assert-True (-not (Test-Path -LiteralPath (Join-Path $dataDir "aethermail.sqlite.rotation-old"))) "rotation recovery did not remove the old database"
  Assert-True (-not (Test-Path -LiteralPath (Join-Path $dataDir "aethermail.sqlite.rotation-tmp"))) "rotation recovery left the temporary database"
  Assert-True (-not ([AetherMailCredentialCheck]::HasGeneric($pendingTarget))) "rotation recovery did not remove the pending credential entry"
  $crashRotatedOutput = & $binary storage show account-1 m1
  Assert-True ($LASTEXITCODE -eq 0) "reopening storage after rotation crash recovery failed"
  Assert-MessageOutput $crashRotatedOutput "rotation crash recovery reopen"
  $crashRotatedPhraseOutput = & $binary storage key backup-phrase
  Assert-True ($LASTEXITCODE -eq 0) "backup-phrase after crash rotation failed"
  $crashRotatedPhraseLine = ($crashRotatedPhraseOutput -join "`n") -split "`r?`n" | Where-Object { ($_ -split '\s+').Count -eq 24 } | Select-Object -First 1
  Assert-True ($null -ne $crashRotatedPhraseLine -and $crashRotatedPhraseLine.Trim().Length -gt 0) "backup-phrase after crash rotation did not print 24 words"
  $checkCrashPhrase = $crashRotatedPhraseLine | & $binary storage key check-phrase
  Assert-True ($LASTEXITCODE -eq 0) "new phrase after crash rotation does not match"
  Assert-True ((($checkCrashPhrase -join "`n").Contains("Recovery phrase matches the active database key."))) "new phrase after crash rotation did not report a match"
  $ErrorActionPreference = "Continue"
  try {
    $oldRuntimeCheck = $rotatedPhraseLine | & $binary storage key check-phrase 2>&1
    Assert-True ($LASTEXITCODE -ne 0) "recovery phrase from before crash rotation still matches"
    Assert-StartupFailure $oldRuntimeCheck @("aethermail: backup key does not match the active database key") "pre-crash phrase after crash rotation"
  } finally {
    $ErrorActionPreference = "Stop"
  }

  $migrationOutput = & $binary storage migrate 2>&1
  $migrationText = ($migrationOutput -join "`n")
  Assert-True ($migrationText.Contains("no plaintext database needs migration")) "migration preview on encrypted store was unexpected: $migrationText"

  # Confirmed plaintext migration against the real Credential Manager using the
  # fixed schema version 1 fixture.
  $fixture = "scripts\fixtures\plaintext-v1.sqlite"
  Assert-True (Test-Path -LiteralPath $fixture -PathType Leaf) "plaintext migration fixture not found: $fixture"
  $migrationDir = Join-Path $workdir "migrate"
  New-Item -ItemType Directory -Force -Path $migrationDir | Out-Null
  Copy-Item -LiteralPath $fixture -Destination (Join-Path $migrationDir "aethermail.sqlite")
  $env:AETHERMAIL_DATA_DIR = $migrationDir
  try {
    $previewOutput = & $binary storage migrate 2>&1
    Assert-True ($LASTEXITCODE -eq 0) "plaintext migration preview failed: $($previewOutput -join ' ')"
    $previewText = ($previewOutput -join "`n")
    Assert-True ($previewText.Contains("Plaintext database migration preview")) "migration preview did not show the preview"
    Assert-True ($previewText.Contains("Schema version: 1")) "migration preview did not show schema version 1"
    Assert-True ($previewText.Contains("Messages: 2")) "migration preview did not show two messages"
    Assert-True ($previewText.Contains("No changes made.")) "migration preview did not say no changes were made"
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $migrationDir "storage.key-id"))) "migration preview created a key identifier"
    $confirmOutput = & $binary storage migrate --confirm 2>&1
    Assert-True ($LASTEXITCODE -eq 0) "confirmed plaintext migration failed: $($confirmOutput -join ' ')"
    $confirmText = ($confirmOutput -join "`n")
    Assert-True ($confirmText.Contains("Migration complete.")) "confirmed migration did not report success"
    Assert-True ($confirmText.Contains("Schema version: 2")) "confirmed migration did not reach schema version 2"
    Assert-True ($confirmText.Contains("Messages: 2")) "confirmed migration did not report two messages"
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $migrationDir "aethermail.sqlite.plaintext-old"))) "confirmed migration left the old plaintext database"
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $migrationDir "aethermail.sqlite.encrypt-tmp"))) "confirmed migration left the temporary encrypted database"
    Assert-True (Test-Path -LiteralPath (Join-Path $migrationDir "storage.key-id") -PathType Leaf) "confirmed migration did not create a key identifier"
    $migratedText = [System.Text.Encoding]::ASCII.GetString([System.IO.File]::ReadAllBytes((Join-Path $migrationDir "aethermail.sqlite")))
    Assert-True (-not $migratedText.Contains("SQLite format 3")) "migrated database still contains SQLite magic text"
    Assert-True (-not $migratedText.Contains("Keyring check subject")) "migrated database still contains plaintext message text"
    $migratedShow = & $binary storage show account-1 m1
    Assert-True ($LASTEXITCODE -eq 0) "reading migrated storage failed"
    Assert-MessageOutput $migratedShow "migrated storage"
  } finally {
    $env:AETHERMAIL_DATA_DIR = $dataDir
  }

  # Crash recovery for plaintext migration on the real Credential Manager.
  $crashMigrateDir = Join-Path $workdir "crash-migrate"
  New-Item -ItemType Directory -Force -Path $crashMigrateDir | Out-Null
  Copy-Item -LiteralPath $fixture -Destination (Join-Path $crashMigrateDir "aethermail.sqlite")
  $env:AETHERMAIL_DATA_DIR = $crashMigrateDir
  try {
    $migrationCrash = Start-CrashingCommand -Dir $crashMigrateDir -Arguments @("storage", "migrate", "--confirm") -CrashPoint "AfterRenameToOld"
    Wait-CrashMarker ($migrationCrash.Marker)
    Stop-CrashingCommand $migrationCrash
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $crashMigrateDir "aethermail.sqlite"))) "crash migration left an active database"
    Assert-True (Test-Path -LiteralPath (Join-Path $crashMigrateDir "aethermail.sqlite.plaintext-old") -PathType Leaf) "crash migration did not leave the old plaintext database"
    Assert-True (Test-Path -LiteralPath (Join-Path $crashMigrateDir "aethermail.sqlite.encrypt-tmp") -PathType Leaf) "crash migration did not leave the temporary encrypted database"
    $ErrorActionPreference = "Continue"
    try {
      $statusOutput = & $binary status 2>&1
      Assert-True ($LASTEXITCODE -ne 0) "crash migration status succeeded"
      Assert-StartupFailure $statusOutput @("aethermail: local storage has an incomplete migration or extra database file") "crash migration status"
      $firstRetry = & $binary storage migrate --confirm 2>&1
      Assert-True ($LASTEXITCODE -ne 0) "crash migration first retry succeeded unexpectedly"
      Assert-StartupFailure $firstRetry @("aethermail: storage migration did not complete; plaintext storage is still active") "crash migration first retry"
    } finally {
      $ErrorActionPreference = "Stop"
    }
    $secondRetry = & $binary storage migrate --confirm 2>&1
    Assert-True ($LASTEXITCODE -eq 0) "crash migration second retry failed: $($secondRetry -join ' ')"
    $secondRetryText = ($secondRetry -join "`n")
    Assert-True ($secondRetryText.Contains("Migration complete.")) "crash migration second retry did not report success"
    Assert-True ($secondRetryText.Contains("Messages: 2")) "crash migration second retry did not report two messages"
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $crashMigrateDir "aethermail.sqlite.plaintext-old"))) "crash migration retry left the old plaintext database"
    Assert-True (-not (Test-Path -LiteralPath (Join-Path $crashMigrateDir "aethermail.sqlite.encrypt-tmp"))) "crash migration retry left the temporary encrypted database"
    Assert-True (Test-Path -LiteralPath (Join-Path $crashMigrateDir "storage.key-id") -PathType Leaf) "crash migration retry did not create a key identifier"
    $crashMigratedShow = & $binary storage show account-1 m1
    Assert-True ($LASTEXITCODE -eq 0) "reading crash-migrated storage failed"
    Assert-MessageOutput $crashMigratedShow "crash-migrated storage"
  } finally {
    $env:AETHERMAIL_DATA_DIR = $dataDir
  }

  # The final key and encrypted message must still work after all checks.
  $finalOutput = & $binary storage show account-1 m1
  Assert-True ($LASTEXITCODE -eq 0) "reopening encrypted storage after fail-closed check failed"
  Assert-MessageOutput $finalOutput "final reopen"
  Assert-True (-not (Test-Path -LiteralPath $testKeyFile)) "the normal build created the test key file"

  Write-Host "Windows Credential Manager check passed with the normal build."
} finally {
  foreach ($cleanupDir in @($dataDir, $migrationDir, $crashMigrateDir)) {
    try {
      Remove-TestKeyEntries $cleanupDir
    } catch {
    }
  }
  Remove-Item -LiteralPath $workdir -Recurse -Force -ErrorAction SilentlyContinue
}
