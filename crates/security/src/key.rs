// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Database key contract and storage key identifier metadata.
//!
//! [`DatabaseKey`] owns one 32-byte key. Its text form is
//! `v1:<64 lowercase hex characters>`.
//!
//! [`StorageKeyId`] owns one 128-bit key identifier. Its text form is
//! `v1:<32 lowercase hex characters>`. The identifier is not secret, but the
//! file helpers reject unsafe paths and keep the file private on Unix.
//!
//! This module does not open SQLite files or read the OS credential store.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;

use zeroize::Zeroizing;

use crate::secret::{SecretId, SecretValue};

const V1_PREFIX: &str = "v1:";
const KEY_BYTES: usize = 32;
const KEY_TEXT_LEN: usize = V1_PREFIX.len() + KEY_BYTES * 2;
const KEY_ID_BYTES: usize = 16;
const KEY_ID_TEXT_LEN: usize = V1_PREFIX.len() + KEY_ID_BYTES * 2;
const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";

/// File name for the storage key identifier next to the database.
pub const STORAGE_KEY_ID_FILE_NAME: &str = "storage.key-id";

/// Fixed errors for the database key and key identifier contract.
///
/// Errors contain no key material, key identifier, path or raw OS error text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyError {
    /// No usable operating-system random source was available.
    GenerationFailed,
    /// Stored key or key identifier text had an invalid format.
    InvalidFormat,
    /// A key identifier path was a symlink or non-regular file, or already
    /// existed when a new file was required.
    InvalidKeyIdPath,
    /// A key identifier file operation failed.
    KeyIdIoFailed,
}

impl fmt::Display for KeyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GenerationFailed => formatter.write_str("database key generation failed"),
            Self::InvalidFormat => formatter.write_str("database key storage format is invalid"),
            Self::InvalidKeyIdPath => formatter.write_str("storage key identifier path is invalid"),
            Self::KeyIdIoFailed => formatter.write_str("storage key identifier file failed"),
        }
    }
}

impl std::error::Error for KeyError {}

/// A 32-byte database key with zeroizing owned bytes.
///
/// The key has no `Debug`, `Display`, `Clone`, `Copy`, `Serialize` or
/// `Deserialize` implementation. Raw bytes are exposed only for the storage
/// open path.
///
/// ```compile_fail
/// fn needs_debug<T: std::fmt::Debug>() {}
/// needs_debug::<aethermail_security::DatabaseKey>();
/// ```
///
/// ```compile_fail
/// fn needs_display<T: std::fmt::Display>() {}
/// needs_display::<aethermail_security::DatabaseKey>();
/// ```
///
/// ```compile_fail
/// fn needs_clone<T: Clone>() {}
/// needs_clone::<aethermail_security::DatabaseKey>();
/// ```
///
/// ```compile_fail
/// fn needs_copy<T: Copy>() {}
/// needs_copy::<aethermail_security::DatabaseKey>();
/// ```
///
/// ```compile_fail
/// fn needs_serialize<T: serde::Serialize>() {}
/// needs_serialize::<aethermail_security::DatabaseKey>();
/// ```
pub struct DatabaseKey(Zeroizing<[u8; KEY_BYTES]>);

impl DatabaseKey {
    /// Generate a new key from operating-system random bytes.
    pub fn generate() -> Result<Self, KeyError> {
        Self::generate_with(getrandom::fill)
    }

    fn generate_with<E>(fill: impl FnOnce(&mut [u8]) -> Result<(), E>) -> Result<Self, KeyError> {
        let mut bytes = Zeroizing::new([0u8; KEY_BYTES]);
        fill(&mut bytes[..]).map_err(|_| KeyError::GenerationFailed)?;
        Ok(Self(bytes))
    }

    /// Decode a key from strict `v1:<64 lowercase hex characters>` text.
    pub fn decode(value: &SecretValue) -> Result<Self, KeyError> {
        let mut bytes = Zeroizing::new([0u8; KEY_BYTES]);
        decode_hex_into(value.expose().as_bytes(), &mut bytes[..])?;
        Ok(Self(bytes))
    }

    /// Encode the key as a redacted, zeroizing `SecretValue`.
    pub fn encode(&self) -> SecretValue {
        let mut text = Zeroizing::new(String::with_capacity(KEY_TEXT_LEN));
        push_prefixed_hex(&self.0[..], &mut text);
        SecretValue::from_zeroizing(text)
    }

    /// Borrow the raw key bytes for the storage open path only.
    ///
    /// The caller must copy the bytes into its own zeroizing buffer and must
    /// not log, format or retain the slice.
    pub fn expose_for_storage(&self) -> &[u8; KEY_BYTES] {
        &self.0
    }

    /// Create a fixed test key.
    ///
    /// This constructor is available only in tests or with the `test-keys`
    /// feature. Use fixed non-production test keys only.
    #[cfg(any(test, feature = "test-keys"))]
    pub fn from_fixed_bytes_for_tests(bytes: [u8; KEY_BYTES]) -> Self {
        Self(Zeroizing::new(bytes))
    }
}

/// A 128-bit storage key identifier.
///
/// The identifier is not secret. Its text form is
/// `v1:<32 lowercase hex characters>`, and it derives the key's `SecretId`.
#[derive(Clone, PartialEq, Eq)]
pub struct StorageKeyId([u8; KEY_ID_BYTES]);

impl StorageKeyId {
    /// Generate a new key identifier from operating-system random bytes.
    pub fn generate() -> Result<Self, KeyError> {
        Self::generate_with(getrandom::fill)
    }

    fn generate_with<E>(fill: impl FnOnce(&mut [u8]) -> Result<(), E>) -> Result<Self, KeyError> {
        let mut bytes = [0u8; KEY_ID_BYTES];
        fill(&mut bytes).map_err(|_| KeyError::GenerationFailed)?;
        Ok(Self(bytes))
    }

    /// Decode a key identifier from strict `v1:<32 lowercase hex characters>` text.
    pub fn decode(value: &str) -> Result<Self, KeyError> {
        let mut bytes = [0u8; KEY_ID_BYTES];
        decode_hex_into(value.as_bytes(), &mut bytes)?;
        Ok(Self(bytes))
    }

    /// Encode the identifier as strict `v1:<32 lowercase hex characters>` text.
    pub fn encode(&self) -> String {
        let mut text = String::with_capacity(KEY_ID_TEXT_LEN);
        push_prefixed_hex(&self.0, &mut text);
        text
    }

    /// Derive the `SecretId` used to store the database key.
    pub fn secret_id(&self) -> SecretId {
        self.secret_id_with_suffix(".key")
    }

    /// Derive the `SecretId` used to hold a pending rotation key.
    pub fn rotation_pending_secret_id(&self) -> SecretId {
        self.secret_id_with_suffix(".pending-key")
    }

    fn secret_id_with_suffix(&self, suffix: &str) -> SecretId {
        let mut text = String::with_capacity(15 + self.0.len() * 2 + suffix.len());
        text.push_str("storage.sqlite.");
        for &byte in &self.0 {
            text.push(hex_char(byte >> 4));
            text.push(hex_char(byte & 0x0f));
        }
        text.push_str(suffix);
        SecretId::new(text).expect("derived storage key identifier is valid")
    }
}

/// Read and validate `storage.key-id` without creating or replacing the file.
///
/// Returns `Ok(None)` only when the path does not exist. A symbolic link or
/// non-regular path is rejected with [`KeyError::InvalidKeyIdPath`]. On Unix,
/// an existing regular file is tightened to mode `0600` through the opened
/// file handle before reading. The content is read through that handle with a
/// bounded buffer and is not rewritten.
pub fn read_storage_key_id(path: &Path) -> Result<Option<StorageKeyId>, KeyError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(KeyError::KeyIdIoFailed),
    };
    if metadata.file_type().is_symlink() || !metadata.file_type().is_file() {
        return Err(KeyError::InvalidKeyIdPath);
    }
    let mut file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(KeyError::KeyIdIoFailed),
    };
    let opened = file.metadata().map_err(|_| KeyError::KeyIdIoFailed)?;
    if !opened.file_type().is_file() {
        return Err(KeyError::InvalidKeyIdPath);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if opened.dev() != metadata.dev() || opened.ino() != metadata.ino() {
            return Err(KeyError::InvalidKeyIdPath);
        }
    }
    enforce_private_file(&file)?;
    let mut bytes = [0u8; KEY_ID_TEXT_LEN + 1];
    let mut read = 0;
    while read < bytes.len() {
        match file.read(&mut bytes[read..]) {
            Ok(0) => break,
            Ok(count) => read += count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return Err(KeyError::KeyIdIoFailed),
        }
    }
    if read != KEY_ID_TEXT_LEN {
        return Err(KeyError::InvalidFormat);
    }
    let text = std::str::from_utf8(&bytes[..read]).map_err(|_| KeyError::InvalidFormat)?;
    StorageKeyId::decode(text).map(Some)
}

/// Create a new `storage.key-id` file with create-new semantics.
///
/// The file must not already exist. On Unix it uses mode `0600`. The file is
/// written as exact `v1:<32 lowercase hex characters>` bytes with no newline.
/// A symbolic link, existing file, directory or other non-regular path is
/// rejected without overwriting it.
pub fn create_storage_key_id(path: &Path, id: &StorageKeyId) -> Result<(), KeyError> {
    match fs::symlink_metadata(path) {
        Ok(_) => return Err(KeyError::InvalidKeyIdPath),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(_) => return Err(KeyError::KeyIdIoFailed),
    }

    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = match options.open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            return Err(KeyError::InvalidKeyIdPath);
        }
        Err(_) => return Err(KeyError::KeyIdIoFailed),
    };

    let write_result = (|| -> Result<(), KeyError> {
        enforce_private_file(&file)?;
        file.write_all(id.encode().as_bytes())
            .map_err(|_| KeyError::KeyIdIoFailed)?;
        file.sync_data().map_err(|_| KeyError::KeyIdIoFailed)?;
        Ok(())
    })();

    if let Err(error) = write_result {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(error);
    }
    Ok(())
}

fn decode_hex_into(text: &[u8], out: &mut [u8]) -> Result<(), KeyError> {
    let expected = V1_PREFIX.len() + out.len() * 2;
    if text.len() != expected || !text.starts_with(V1_PREFIX.as_bytes()) {
        return Err(KeyError::InvalidFormat);
    }
    let hex = &text[V1_PREFIX.len()..];
    for (index, out_byte) in out.iter_mut().enumerate() {
        let high = decode_hex_nibble(hex[index * 2]).ok_or(KeyError::InvalidFormat)?;
        let low = decode_hex_nibble(hex[index * 2 + 1]).ok_or(KeyError::InvalidFormat)?;
        *out_byte = (high << 4) | low;
    }
    Ok(())
}

fn decode_hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

fn hex_char(nibble: u8) -> char {
    HEX_DIGITS[(nibble & 0x0f) as usize] as char
}

fn push_prefixed_hex(bytes: &[u8], out: &mut String) {
    out.push_str(V1_PREFIX);
    for &byte in bytes {
        out.push(hex_char(byte >> 4));
        out.push(hex_char(byte & 0x0f));
    }
}

#[cfg(unix)]
fn enforce_private_file(file: &File) -> Result<(), KeyError> {
    use std::os::unix::fs::PermissionsExt;
    file.set_permissions(fs::Permissions::from_mode(0o600))
        .map_err(|_| KeyError::KeyIdIoFailed)
}

#[cfg(not(unix))]
fn enforce_private_file(_file: &File) -> Result<(), KeyError> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        DatabaseKey, KeyError, STORAGE_KEY_ID_FILE_NAME, StorageKeyId, create_storage_key_id,
        read_storage_key_id,
    };
    use crate::secret::{OsSecretStore, SecretId, SecretStore, SecretValue};
    use keyring_core::CredentialStore;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::time::{SystemTime, UNIX_EPOCH};

    const FIXED_KEY_TEXT: &str =
        "v1:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
    const FIXED_KEY_ID_TEXT: &str = "v1:000102030405060708090a0b0c0d0e0f";

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(label: &str) -> Self {
            let unique = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system clock is before the Unix epoch")
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "aethermail-key-{label}-{}-{unique}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("create test directory");
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn fixed_key_bytes() -> [u8; 32] {
        std::array::from_fn(|index| index as u8)
    }

    fn mock_store() -> OsSecretStore {
        let store: Arc<CredentialStore> =
            keyring_core::mock::Store::new().expect("create mock store");
        OsSecretStore::with_store(store)
    }

    #[test]
    fn generated_keys_have_32_bytes_and_differ() {
        let first = DatabaseKey::generate().expect("generate first key");
        let second = DatabaseKey::generate().expect("generate second key");

        assert_eq!(first.expose_for_storage().len(), 32);
        assert_ne!(first.expose_for_storage(), second.expose_for_storage());
        assert_eq!(first.encode().expose().len(), 67);
    }

    #[test]
    fn key_generation_failure_is_fixed() {
        let result = DatabaseKey::generate_with(|_| Err::<(), ()>(()));

        match result {
            Err(error) => {
                assert_eq!(error, KeyError::GenerationFailed);
                assert_eq!(error.to_string(), "database key generation failed");
                assert_eq!(format!("{error:?}"), "GenerationFailed");
            }
            Ok(_) => panic!("expected key generation to fail"),
        }
    }

    #[test]
    fn fixed_key_round_trips_and_is_redacted() {
        let key = DatabaseKey::from_fixed_bytes_for_tests(fixed_key_bytes());
        let encoded = key.encode();

        assert_eq!(encoded.expose(), FIXED_KEY_TEXT);
        assert_eq!(format!("{encoded:?}"), "SecretValue([REDACTED])");
        assert!(!format!("{encoded:?}").contains("000102"));

        let decoded = DatabaseKey::decode(&encoded).expect("decode fixed key");
        assert_eq!(decoded.expose_for_storage(), key.expose_for_storage());
    }

    #[test]
    fn invalid_key_text_is_rejected() {
        let valid = format!("v1:{}", "0".repeat(64));
        let cases = [
            String::new(),
            "v1:".to_owned(),
            format!("v0:{}", "0".repeat(64)),
            format!("v2:{}", "0".repeat(64)),
            format!("V1:{}", "0".repeat(64)),
            format!("v1:{}", "0".repeat(63)),
            format!("v1:{}", "0".repeat(65)),
            format!("{valid}\n"),
            format!(" {valid}"),
            format!("v1:{} ", "0".repeat(63)),
            format!("v1:{}\n", "0".repeat(63)),
            format!("v1:{}", "A".repeat(64)),
            format!("0x{}", "0".repeat(64)),
            format!("v1:{}g", "0".repeat(63)),
            format!("v1:{}", "é".repeat(32)),
            format!("v1:{}\0", "0".repeat(64)),
        ];

        for text in cases {
            let value = SecretValue::new(text);
            match DatabaseKey::decode(&value) {
                Err(error) => assert_eq!(error, KeyError::InvalidFormat),
                Ok(_) => panic!("expected invalid key format"),
            }
        }
    }

    #[test]
    fn key_error_text_is_fixed() {
        for (error, text) in [
            (KeyError::GenerationFailed, "database key generation failed"),
            (
                KeyError::InvalidFormat,
                "database key storage format is invalid",
            ),
            (
                KeyError::InvalidKeyIdPath,
                "storage key identifier path is invalid",
            ),
            (
                KeyError::KeyIdIoFailed,
                "storage key identifier file failed",
            ),
        ] {
            assert_eq!(error.to_string(), text);
            assert!(!format!("{error:?}").contains("000102"));
            assert!(!error.to_string().contains("000102"));
        }
    }

    #[test]
    fn fixed_key_id_round_trips_and_derives_secret_id() {
        let encoded_from_bytes = StorageKeyId(std::array::from_fn(|index| index as u8));
        assert_eq!(encoded_from_bytes.encode(), FIXED_KEY_ID_TEXT);

        let id = StorageKeyId::decode(FIXED_KEY_ID_TEXT).expect("decode fixed key id");
        assert_eq!(id.encode(), FIXED_KEY_ID_TEXT);
        assert_eq!(
            id.secret_id().as_str(),
            "storage.sqlite.000102030405060708090a0b0c0d0e0f.key"
        );
        assert_eq!(id.secret_id().as_str().len(), 51);
        assert_eq!(
            id.rotation_pending_secret_id().as_str(),
            "storage.sqlite.000102030405060708090a0b0c0d0e0f.pending-key"
        );
        assert!(!id.secret_id().as_str().contains(':'));
        assert_eq!(
            SecretId::new(id.secret_id().as_str()).expect("valid derived secret id"),
            id.secret_id()
        );
    }

    #[test]
    fn generated_key_ids_have_16_bytes_and_differ() {
        let first = StorageKeyId::generate().expect("generate first key id");
        let second = StorageKeyId::generate().expect("generate second key id");

        assert_eq!(first.encode().len(), 35);
        assert_ne!(first.encode(), second.encode());
    }

    #[test]
    fn key_id_generation_failure_is_fixed() {
        let result = StorageKeyId::generate_with(|_| Err::<(), ()>(()));

        match result {
            Err(error) => assert_eq!(error, KeyError::GenerationFailed),
            Ok(_) => panic!("expected key identifier generation to fail"),
        }
    }

    #[test]
    fn invalid_key_id_text_is_rejected() {
        let cases = [
            String::new(),
            "v1:".to_owned(),
            format!("v0:{}", "0".repeat(32)),
            format!("V1:{}", "0".repeat(32)),
            format!("v1:{}", "0".repeat(31)),
            format!("v1:{}", "0".repeat(33)),
            format!("{FIXED_KEY_ID_TEXT}\n"),
            format!("v1:{} ", "0".repeat(31)),
            format!("v1:{}\n", "0".repeat(31)),
            format!(" {FIXED_KEY_ID_TEXT}"),
            format!("v1:{}", "é".repeat(16)),
            format!("v1:{}", "A".repeat(32)),
            format!("v1:{}g", "0".repeat(31)),
        ];

        for text in cases {
            match StorageKeyId::decode(&text) {
                Err(error) => assert_eq!(error, KeyError::InvalidFormat),
                Ok(_) => panic!("expected invalid key identifier format"),
            }
        }
    }

    #[test]
    fn key_id_file_is_created_and_read_without_overwrite() {
        let dir = TestDir::new("create");
        let path = dir.path().join(STORAGE_KEY_ID_FILE_NAME);

        assert!(read_storage_key_id(&path).expect("read missing").is_none());

        let id = StorageKeyId::decode(FIXED_KEY_ID_TEXT).expect("decode key id");
        create_storage_key_id(&path, &id).expect("create key id file");
        assert_eq!(
            fs::read(&path).expect("read key id bytes"),
            FIXED_KEY_ID_TEXT.as_bytes()
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path)
                .expect("read key id metadata")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);
        }

        let loaded = read_storage_key_id(&path)
            .expect("read existing key id")
            .expect("key id exists");
        assert_eq!(loaded.encode(), id.encode());

        let other = StorageKeyId::generate().expect("generate other key id");
        match create_storage_key_id(&path, &other) {
            Err(error) => assert_eq!(error, KeyError::InvalidKeyIdPath),
            Ok(()) => panic!("expected existing key id path to be rejected"),
        }
        assert_eq!(
            fs::read(&path).expect("read key id bytes after reject"),
            FIXED_KEY_ID_TEXT.as_bytes()
        );
    }

    #[test]
    fn invalid_key_id_file_text_is_rejected() {
        let dir = TestDir::new("invalid-text");
        let path = dir.path().join(STORAGE_KEY_ID_FILE_NAME);
        fs::write(&path, b"v2:00000000000000000000000000000000").expect("write invalid key id");

        match read_storage_key_id(&path) {
            Err(error) => assert_eq!(error, KeyError::InvalidFormat),
            Ok(_) => panic!("expected invalid key id file text to be rejected"),
        }
    }

    #[test]
    fn oversized_key_id_file_is_rejected() {
        let dir = TestDir::new("oversized-text");
        let path = dir.path().join(STORAGE_KEY_ID_FILE_NAME);
        let mut content = FIXED_KEY_ID_TEXT.as_bytes().to_vec();
        content.extend_from_slice(b"extra");
        fs::write(&path, content).expect("write oversized key id");

        match read_storage_key_id(&path) {
            Err(error) => assert_eq!(error, KeyError::InvalidFormat),
            Ok(_) => panic!("expected oversized key id file text to be rejected"),
        }
    }

    #[test]
    fn non_regular_key_id_path_is_rejected_without_path_leak() {
        let dir = TestDir::new("directory-path");
        let path = dir.path().join(STORAGE_KEY_ID_FILE_NAME);
        fs::create_dir(&path).expect("create directory at key id path");

        let error = match read_storage_key_id(&path) {
            Err(error) => error,
            Ok(_) => panic!("expected directory key id path to be rejected"),
        };
        assert_eq!(error, KeyError::InvalidKeyIdPath);
        let path_text = path.display().to_string();
        assert!(!error.to_string().contains(&path_text));
        assert!(!format!("{error:?}").contains(&path_text));

        let id = StorageKeyId::decode(FIXED_KEY_ID_TEXT).expect("decode key id");
        match create_storage_key_id(&path, &id) {
            Err(error) => assert_eq!(error, KeyError::InvalidKeyIdPath),
            Ok(()) => panic!("expected directory key id path to be rejected"),
        }
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_key_id_path_is_rejected() {
        use std::os::unix::fs::symlink;

        let dir = TestDir::new("symlink-path");
        let target = dir.path().join("target.txt");
        let link = dir.path().join(STORAGE_KEY_ID_FILE_NAME);
        fs::write(&target, FIXED_KEY_ID_TEXT).expect("write symlink target");
        symlink(&target, &link).expect("create symlink");

        match read_storage_key_id(&link) {
            Err(error) => assert_eq!(error, KeyError::InvalidKeyIdPath),
            Ok(_) => panic!("expected symlink key id path to be rejected"),
        }

        let id = StorageKeyId::decode(FIXED_KEY_ID_TEXT).expect("decode key id");
        match create_storage_key_id(&link, &id) {
            Err(error) => assert_eq!(error, KeyError::InvalidKeyIdPath),
            Ok(()) => panic!("expected symlink key id path to be rejected"),
        }
        assert_eq!(
            fs::read(&target).expect("read symlink target"),
            FIXED_KEY_ID_TEXT.as_bytes()
        );
    }

    #[cfg(unix)]
    #[test]
    fn existing_key_id_file_permissions_are_set_private() {
        use std::os::unix::fs::PermissionsExt;

        let dir = TestDir::new("permissions");
        let path = dir.path().join(STORAGE_KEY_ID_FILE_NAME);
        fs::write(&path, FIXED_KEY_ID_TEXT).expect("write key id");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644))
            .expect("set loose permissions");

        let loaded = read_storage_key_id(&path)
            .expect("read key id")
            .expect("key id exists");
        assert_eq!(loaded.encode(), FIXED_KEY_ID_TEXT);
        let mode = fs::metadata(&path)
            .expect("read key id metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }

    #[test]
    fn derived_secret_id_round_trips_key_through_mock_store() {
        let store = mock_store();
        let key_id = StorageKeyId::decode(FIXED_KEY_ID_TEXT).expect("decode key id");
        let secret_id = key_id.secret_id();
        let key = DatabaseKey::from_fixed_bytes_for_tests(fixed_key_bytes());

        assert!(store.get(&secret_id).expect("get missing key").is_none());

        let encoded = key.encode();
        store.set(&secret_id, &encoded).expect("store key");
        let loaded = store
            .get(&secret_id)
            .expect("get stored key")
            .expect("stored key exists");
        let decoded = DatabaseKey::decode(&loaded).expect("decode stored key");
        assert_eq!(decoded.expose_for_storage(), key.expose_for_storage());
    }
}
