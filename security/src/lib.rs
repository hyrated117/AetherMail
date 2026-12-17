// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Security boundaries for AetherMail AI.
//!
//! This crate currently provides:
//!
//! - capability identifiers and built-in policy decisions;
//! - an append-only local audit log;
//! - the secret-store interface and operating-system credential store backend;
//! - the database key contract, key identifier metadata and key failure and
//!   migration audit action names.
//!
//! It does not wire secret storage into core startup or clients and does not
//! open SQLite files. It also does not provide a prompt firewall, AI output
//! validation, or an attachment sandbox yet. Those controls stay on the roadmap
//! and must not be described as implemented.

#![forbid(unsafe_code)]

pub mod audit;
pub mod capability;
pub mod key;
pub mod policy;
pub mod secret;

pub use audit::{AuditAction, AuditError, AuditEvent, AuditLog};
pub use capability::Capability;
pub use key::{
    DatabaseKey, KeyError, STORAGE_KEY_ID_FILE_NAME, StorageKeyId, create_storage_key_id,
    read_storage_key_id,
};
pub use policy::{Decision, PolicyEngine, RuntimeMode};
pub use secret::{OsSecretStore, SecretId, SecretStore, SecretStoreError, SecretValue};
