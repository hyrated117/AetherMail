// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Security boundaries for AetherMail AI.
//!
//! This crate provides:
//!
//! - capability identifiers and built-in policy decisions;
//! - explicit permission checks and deny-by-default permission errors;
//! - an append-only local audit log and verifier;
//! - the secret-store interface and operating-system credential store backend;
//! - foundational prompt firewall and attachment policy interfaces;
//! - redaction wrappers for private diagnostic values;
//! - the database key contract, key identifier metadata and backup helpers.
//!
//! It does not open SQLite files. It does not provide an attachment sandbox,
//! OAuth or token rotation.

#![forbid(unsafe_code)]

pub mod attachment;
pub mod audit;
pub mod backup;
pub mod capability;
pub mod key;
pub mod permission;
pub mod policy;
pub mod prompt;
pub mod redaction;
pub mod secret;

pub use attachment::{
    AttachmentDecision, AttachmentDescriptor, AttachmentPolicy, AttachmentPolicyError,
    DefaultAttachmentPolicy, MAX_ATTACHMENT_BYTES,
};
pub use audit::{
    AUDIT_CHECKPOINT_FILE_NAME, AUDIT_FILE_NAME, AUDIT_LEGACY_FILE_NAME, AuditAction, AuditCount,
    AuditEntry, AuditError, AuditEvent, AuditIntegrityReason, AuditLog, AuditReason, AuditResult,
    AuditVerification, AuditVerifyError, verify_audit_log,
};
pub use backup::{
    BackupError, export_backup_file, import_backup_file, recover_from_phrase, recovery_phrase,
};
pub use capability::Capability;
pub use key::{
    DatabaseKey, KeyError, STORAGE_KEY_ID_FILE_NAME, StorageKeyId, create_storage_key_id,
    read_storage_key_id,
};
pub use permission::{Permission, PermissionDenied, PermissionService, SecuritySettings};
pub use policy::{Decision, PolicyEngine, RuntimeMode};
pub use prompt::{BaselinePromptFirewall, FirewallDecision, FirewallError, PromptFirewall};
pub use redaction::Redacted;
#[cfg(any(test, feature = "test-keys"))]
pub use secret::MemorySecretStore;
#[cfg(feature = "test-keys")]
pub use secret::{FileSecretStore, TEST_SECRET_STORE_ENV};
pub use secret::{
    OsSecretStore, SecretId, SecretStore, SecretStoreError, SecretValue, open_default_secret_store,
};
