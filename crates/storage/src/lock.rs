// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Cross-process lock for one data directory.
//!
//! Normal sessions hold a shared lock while storage is open. Migration holds
//! an exclusive lock for its full copy and swap. The lock file stays in place
//! and the OS releases the lock when a process exits.

use std::fs::{self, File, OpenOptions};
use std::path::Path;

use crate::error::StorageError;

/// File name of the storage lock inside the data directory.
pub const STORAGE_LOCK_FILE_NAME: &str = "storage.lock";

/// Held OS file lock. Dropping it releases the lock.
pub struct StorageLock {
    _file: File,
}

/// Take a shared lock for a normal storage session.
///
/// Use this when a caller needs to block migration and key rotation while it
/// reads or writes storage without opening the synchronous [`crate::Database`].
pub fn acquire_shared(data_dir: &Path) -> Result<StorageLock, StorageError> {
    acquire(data_dir, false)
}

/// Take an exclusive lock for migration or key rotation.
pub fn acquire_exclusive(data_dir: &Path) -> Result<StorageLock, StorageError> {
    acquire(data_dir, true)
}

fn acquire(data_dir: &Path, exclusive: bool) -> Result<StorageLock, StorageError> {
    let path = data_dir.join(STORAGE_LOCK_FILE_NAME);
    match fs::symlink_metadata(&path) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() || !metadata.file_type().is_file() {
                return Err(StorageError::InvalidPath);
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err(StorageError::IoFailed),
    }

    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.open(&path).map_err(|_| StorageError::IoFailed)?;
    let metadata = file.metadata().map_err(|_| StorageError::IoFailed)?;
    if !metadata.file_type().is_file() {
        return Err(StorageError::InvalidPath);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o600))
            .map_err(|_| StorageError::IoFailed)?;
    }

    let result = if exclusive {
        file.try_lock()
    } else {
        file.try_lock_shared()
    };
    match result {
        Ok(()) => Ok(StorageLock { _file: file }),
        Err(std::fs::TryLockError::WouldBlock) => Err(StorageError::InUse),
        Err(_) => Err(StorageError::IoFailed),
    }
}

#[cfg(test)]
mod tests {
    use super::{acquire_exclusive, acquire_shared};
    use crate::error::StorageError;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(label: &str) -> Self {
            let unique = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system clock")
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "aethermail-lock-{label}-{}-{unique}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("create temp dir");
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

    #[test]
    fn shared_locks_coexist_and_block_exclusive_migration() {
        let dir = TestDir::new("shared");
        let first = acquire_shared(dir.path()).expect("first shared lock");
        let second = acquire_shared(dir.path()).expect("second shared lock");
        assert!(matches!(
            acquire_exclusive(dir.path()),
            Err(StorageError::InUse)
        ));
        drop(first);
        assert!(matches!(
            acquire_exclusive(dir.path()),
            Err(StorageError::InUse)
        ));
        drop(second);
        let exclusive = acquire_exclusive(dir.path()).expect("exclusive lock");
        assert!(matches!(
            acquire_shared(dir.path()),
            Err(StorageError::InUse)
        ));
        drop(exclusive);
        acquire_shared(dir.path()).expect("lock released after drop");
    }

    #[cfg(unix)]
    #[test]
    fn lock_rejects_symlink_and_sets_private_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TestDir::new("permissions");
        let lock = acquire_shared(dir.path()).expect("lock");
        drop(lock);
        let path = dir.path().join(super::STORAGE_LOCK_FILE_NAME);
        assert_eq!(
            fs::metadata(&path).expect("metadata").permissions().mode() & 0o777,
            0o600
        );
        fs::remove_file(&path).expect("remove lock");
        let target = dir.path().join("target");
        fs::write(&target, b"x").expect("write target");
        std::os::unix::fs::symlink(&target, &path).expect("symlink lock");
        assert!(matches!(
            acquire_shared(dir.path()),
            Err(StorageError::InvalidPath)
        ));
    }
}
