// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Key backup and recovery helpers.
//!
//! These helpers never change the database or credential store. Callers decide
//! when to store a recovered key.

use std::fs;
use std::io::{Read, Write};
use std::path::Path;

use argon2::Argon2;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use getrandom::fill as getrandom_fill;
use zeroize::Zeroizing;

use crate::key::DatabaseKey;

const BACKUP_MAGIC: &[u8; 4] = b"AEBK";
const BACKUP_VERSION: u8 = 1;
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 24;
const KEY_LEN: usize = 32;
const TAG_LEN: usize = 16;
const HEADER_LEN: usize = BACKUP_MAGIC.len() + 1 + SALT_LEN + NONCE_LEN;
const BACKUP_FILE_LEN: usize = HEADER_LEN + KEY_LEN + TAG_LEN;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupError {
    InvalidPhrase,
    InvalidFile,
    IoFailed,
    CryptoFailed,
    InvalidPassphrase,
}

impl std::fmt::Display for BackupError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidPhrase => formatter.write_str("recovery phrase is invalid"),
            Self::InvalidFile => formatter.write_str("backup file is invalid"),
            Self::IoFailed => formatter.write_str("backup file operation failed"),
            Self::CryptoFailed => formatter.write_str("backup cryptography failed"),
            Self::InvalidPassphrase => formatter.write_str("backup passphrase is invalid"),
        }
    }
}

impl std::error::Error for BackupError {}

/// Encode a database key as a 24-word recovery phrase.
pub fn recovery_phrase(key: &DatabaseKey) -> String {
    let mnemonic = bip39::Mnemonic::from_entropy(key.expose_for_storage())
        .expect("32 bytes is valid BIP-39 entropy");
    mnemonic.to_string()
}

fn key_from_bytes(bytes: &[u8], invalid: BackupError) -> Result<DatabaseKey, BackupError> {
    let mut text = Zeroizing::new(String::with_capacity(67));
    text.push_str("v1:");
    for &byte in bytes {
        for nibble in [byte >> 4, byte & 0x0f] {
            text.push(char::from(b"0123456789abcdef"[nibble as usize]));
        }
    }
    let value = crate::secret::SecretValue::from_zeroizing(text);
    DatabaseKey::decode(&value).map_err(|_| invalid)
}

/// Decode a database key from a recovery phrase.
pub fn recover_from_phrase(phrase: &str) -> Result<DatabaseKey, BackupError> {
    let mnemonic = bip39::Mnemonic::parse_in(bip39::Language::English, phrase.trim())
        .map_err(|_| BackupError::InvalidPhrase)?;
    let entropy = Zeroizing::new(mnemonic.to_entropy());
    if entropy.len() != KEY_LEN {
        return Err(BackupError::InvalidPhrase);
    }
    key_from_bytes(&entropy, BackupError::InvalidPhrase)
}

/// Write a passphrase-encrypted backup file for the database key.
pub fn export_backup_file(
    key: &DatabaseKey,
    passphrase: &str,
    path: &Path,
) -> Result<(), BackupError> {
    if passphrase.is_empty() {
        return Err(BackupError::InvalidPassphrase);
    }
    let mut salt = [0u8; SALT_LEN];
    let mut nonce = [0u8; NONCE_LEN];
    getrandom_fill(&mut salt).map_err(|_| BackupError::CryptoFailed)?;
    getrandom_fill(&mut nonce).map_err(|_| BackupError::CryptoFailed)?;

    let mut derived = Zeroizing::new([0u8; KEY_LEN]);
    Argon2::default()
        .hash_password_into(passphrase.as_bytes(), &salt, &mut *derived)
        .map_err(|_| BackupError::CryptoFailed)?;

    let cipher = XChaCha20Poly1305::new_from_slice(derived.as_slice())
        .map_err(|_| BackupError::CryptoFailed)?;
    let nonce = XNonce::try_from(nonce.as_slice()).map_err(|_| BackupError::CryptoFailed)?;
    let ciphertext = cipher
        .encrypt(&nonce, key.expose_for_storage().as_slice())
        .map_err(|_| BackupError::CryptoFailed)?;

    let mut file = open_backup_file(path)?;
    file.write_all(BACKUP_MAGIC)
        .map_err(|_| BackupError::IoFailed)?;
    file.write_all(&[BACKUP_VERSION])
        .map_err(|_| BackupError::IoFailed)?;
    file.write_all(&salt).map_err(|_| BackupError::IoFailed)?;
    file.write_all(&nonce).map_err(|_| BackupError::IoFailed)?;
    file.write_all(&ciphertext)
        .map_err(|_| BackupError::IoFailed)?;
    file.sync_all().map_err(|_| BackupError::IoFailed)?;
    Ok(())
}

fn open_backup_file(path: &Path) -> Result<fs::File, BackupError> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path).map_err(|_| BackupError::IoFailed)
}

/// Read a passphrase-encrypted backup file and return the database key.
pub fn import_backup_file(path: &Path, passphrase: &str) -> Result<DatabaseKey, BackupError> {
    if passphrase.is_empty() {
        return Err(BackupError::InvalidPassphrase);
    }
    let file = fs::File::open(path).map_err(|_| BackupError::IoFailed)?;
    let mut bytes = Vec::with_capacity(BACKUP_FILE_LEN);
    file.take((BACKUP_FILE_LEN + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| BackupError::IoFailed)?;
    if bytes.len() != BACKUP_FILE_LEN {
        return Err(BackupError::InvalidFile);
    }
    if &bytes[..BACKUP_MAGIC.len()] != BACKUP_MAGIC {
        return Err(BackupError::InvalidFile);
    }
    if bytes[BACKUP_MAGIC.len()] != BACKUP_VERSION {
        return Err(BackupError::InvalidFile);
    }
    let salt_start = BACKUP_MAGIC.len() + 1;
    let salt = &bytes[salt_start..salt_start + SALT_LEN];
    let nonce_start = salt_start + SALT_LEN;
    let nonce = &bytes[nonce_start..nonce_start + NONCE_LEN];
    let ciphertext = &bytes[HEADER_LEN..];

    let mut derived = Zeroizing::new([0u8; KEY_LEN]);
    Argon2::default()
        .hash_password_into(passphrase.as_bytes(), salt, &mut *derived)
        .map_err(|_| BackupError::CryptoFailed)?;

    let cipher = XChaCha20Poly1305::new_from_slice(derived.as_slice())
        .map_err(|_| BackupError::CryptoFailed)?;
    let nonce = XNonce::try_from(nonce).map_err(|_| BackupError::InvalidFile)?;
    let plaintext = Zeroizing::new(
        cipher
            .decrypt(&nonce, ciphertext)
            .map_err(|_| BackupError::InvalidPassphrase)?,
    );

    if plaintext.len() != KEY_LEN {
        return Err(BackupError::InvalidFile);
    }
    key_from_bytes(&plaintext, BackupError::InvalidFile)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key::DatabaseKey;
    use std::env::temp_dir;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(label: &str) -> std::path::PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        temp_dir().join(format!("aethermail-backup-{label}-{unique}"))
    }

    #[test]
    fn recovery_phrase_round_trips() {
        let key = DatabaseKey::from_fixed_bytes_for_tests([7u8; 32]);
        let phrase = recovery_phrase(&key);
        let restored = recover_from_phrase(&phrase).expect("restore");
        assert_eq!(restored.expose_for_storage(), key.expose_for_storage());
    }

    #[test]
    fn invalid_phrase_is_rejected() {
        assert!(recover_from_phrase("not a valid phrase").is_err());
    }

    #[test]
    fn backup_file_round_trips() {
        let key = DatabaseKey::from_fixed_bytes_for_tests([9u8; 32]);
        let path = temp_path("backup");
        export_backup_file(&key, "passphrase", &path).expect("export");
        let restored = import_backup_file(&path, "passphrase").expect("import");
        assert_eq!(restored.expose_for_storage(), key.expose_for_storage());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn wrong_passphrase_is_rejected() {
        let key = DatabaseKey::from_fixed_bytes_for_tests([9u8; 32]);
        let path = temp_path("wrong");
        export_backup_file(&key, "passphrase", &path).expect("export");
        assert!(import_backup_file(&path, "wrong-passphrase").is_err());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn backup_file_rejects_extra_bytes_as_invalid() {
        let key = DatabaseKey::from_fixed_bytes_for_tests([9u8; 32]);
        let path = temp_path("extra-bytes");
        export_backup_file(&key, "passphrase", &path).expect("export");
        let mut bytes = fs::read(&path).expect("read backup");
        bytes.extend_from_slice(&[0u8; 1024]);
        fs::write(&path, bytes).expect("write oversized backup");
        if !matches!(
            import_backup_file(&path, "passphrase"),
            Err(BackupError::InvalidFile)
        ) {
            panic!("oversized backup must fail as invalid file");
        }
        let _ = std::fs::remove_file(path);
    }

    #[cfg(unix)]
    #[test]
    fn unix_backup_file_has_private_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let key = DatabaseKey::from_fixed_bytes_for_tests([9u8; 32]);
        let path = temp_path("permissions");
        export_backup_file(&key, "passphrase", &path).expect("export");
        let mode = fs::metadata(&path).expect("metadata").permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let _ = std::fs::remove_file(path);
    }
}
