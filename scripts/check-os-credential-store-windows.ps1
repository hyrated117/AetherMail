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
}
'@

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

$migrationOutput = & $binary storage migrate 2>&1
$migrationText = ($migrationOutput -join "`n")
Assert-True ($migrationText.Contains("no plaintext database needs migration")) "migration preview on encrypted store was unexpected: $migrationText"

# The original key and encrypted message must still work after the failure.
$finalOutput = & $binary storage show account-1 m1
Assert-True ($LASTEXITCODE -eq 0) "reopening encrypted storage after fail-closed check failed"
Assert-MessageOutput $finalOutput "final reopen"
Assert-True (-not (Test-Path -LiteralPath $testKeyFile)) "the normal build created the test key file"

Remove-Item -LiteralPath $workdir -Recurse -Force -ErrorAction SilentlyContinue
Write-Host "Windows Credential Manager check passed with the normal build."
