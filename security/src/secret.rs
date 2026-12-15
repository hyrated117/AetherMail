// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Contract for native secret storage.
//!
//! This module defines the interface only. It has no production backend and no
//! command reads or writes secrets yet. The native backend (for example, the
//! operating system credential store) arrives with the OAuth stage. The tests
//! below use no fake store; they check the contract types only.

use std::fmt;

/// A validated identifier for a stored secret, such as `oauth.gmail.refresh`.
///
/// Identifiers are ASCII names, not secret values. They may contain lowercase
/// and uppercase letters, digits, `.`, `_`, `-` and `/`, with a maximum length
/// of 128 bytes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SecretId(String);

impl SecretId {
    /// Create a validated secret identifier.
    ///
    /// Returns [`SecretStoreError::InvalidId`] when the value is empty, longer
    /// than 128 bytes, or contains a character outside the allowed set.
    pub fn new(value: impl Into<String>) -> Result<Self, SecretStoreError> {
        let value = value.into();
        let valid = !value.is_empty()
            && value.len() <= 128
            && value.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-' | b'/')
            });

        if valid {
            Ok(Self(value))
        } else {
            Err(SecretStoreError::InvalidId)
        }
    }

    /// View the identifier.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SecretId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// A secret value that is redacted from debug output.
///
/// The value is not serializable. Backends must not write it to logs, audit
/// events or error messages. This type does not guarantee memory zeroization.
#[derive(Clone, PartialEq, Eq)]
pub struct SecretValue(String);

impl SecretValue {
    /// Wrap a secret value.
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Expose the secret to a backend or protocol implementation.
    ///
    /// Call this only at the point where the value is needed.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SecretValue([REDACTED])")
    }
}

/// Errors returned by a secret-store backend.
///
/// Error messages must not contain secret values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecretStoreError {
    /// The identifier is empty, too long, or contains invalid characters.
    InvalidId,
    /// No usable native secret storage is available on this system.
    Unavailable(String),
    /// The backend refused the operation.
    Denied(String),
    /// The backend failed for another reason.
    Backend(String),
}

impl fmt::Display for SecretStoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidId => formatter.write_str("secret identifier is invalid"),
            Self::Unavailable(detail) => {
                write!(formatter, "secret storage is unavailable: {detail}")
            }
            Self::Denied(detail) => {
                write!(formatter, "secret storage denied the request: {detail}")
            }
            Self::Backend(detail) => write!(formatter, "secret storage failed: {detail}"),
        }
    }
}

impl std::error::Error for SecretStoreError {}

/// Native secret storage used by authentication and encryption code.
///
/// Implementations must store values in an operating-system-protected store
/// and must never log secret material. This crate ships no implementation yet.
pub trait SecretStore: Send + Sync {
    /// Store or replace a secret.
    fn set(&self, id: &SecretId, value: &SecretValue) -> Result<(), SecretStoreError>;

    /// Read a secret. Returns `Ok(None)` when the identifier is not present.
    fn get(&self, id: &SecretId) -> Result<Option<SecretValue>, SecretStoreError>;

    /// Delete a secret. Deleting a missing identifier is not an error.
    fn delete(&self, id: &SecretId) -> Result<(), SecretStoreError>;
}

#[cfg(test)]
mod tests {
    use super::{SecretId, SecretStore, SecretStoreError, SecretValue};

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn secret_store_trait_is_object_safe_and_thread_safe() {
        assert_send_sync::<Box<dyn SecretStore>>();
    }

    #[test]
    fn secret_ids_are_validated() {
        assert!(SecretId::new("oauth/gmail/refresh-token").is_ok());
        assert!(SecretId::new("").is_err());
        assert!(SecretId::new("contains space").is_err());
        assert!(SecretId::new("x".repeat(129)).is_err());
        assert_eq!(SecretId::new("bad id"), Err(SecretStoreError::InvalidId));
    }

    #[test]
    fn secret_values_are_redacted_from_debug_output() {
        let value = SecretValue::new("do-not-print-this-token");

        assert_eq!(format!("{value:?}"), "SecretValue([REDACTED])");
        assert!(!format!("{value:?}").contains("do-not-print-this-token"));
        assert_eq!(value.expose(), "do-not-print-this-token");
    }
}
