# OS Secret Store Design

Status: Implemented design record. The `OsSecretStore` backend exists in the
`security` crate. It is not wired into core startup or the CLI yet.

- 2026-12-15: The encrypted storage slice 2 key contract changes `SecretValue`
  to own a zeroizing Rust string buffer. Copies made by an OS backend, platform
  library, allocator, swap, hibernation, core dump or crash dump are still
  outside the guarantee.

## Intent

Implement the local secret-storage backend for the existing `SecretStore` trait
without adding a secret file format, custom cryptography or client wiring. The
backend uses the operating system credential store so secret values stay under
the operating system's protection.

## Goals

- Add `OsSecretStore`, a `SecretStore` implementation for macOS Keychain,
  Windows Credential Manager and Linux Secret Service.
- Store one credential entry per `SecretId`, under one stable application
  service name.
- Map backend errors to `SecretStoreError` without including secret values,
  secret bytes or raw platform error text.
- Test the full set, get and delete behaviour with an in-memory mock store.
- Keep the CLI and core startup unchanged.

## Non-goals

- No core startup wiring, CLI commands, OAuth or mail callers.
- No encrypted secret file, passphrase, fallback store or file format.
- No new audit events for secret access in this slice.
- No guarantee for copies made by an OS backend, platform library, allocator,
  swap, hibernation, core dump or crash dump. After the slice 2 key contract,
  `SecretValue` owns a zeroizing Rust string buffer; the change-record note
  above records that update.
- No changes to policy, SQLite storage or client boundaries.

## Constraints

- No new `unsafe` code in this workspace.
- Use the existing `SecretStore`, `SecretId`, `SecretValue` and
  `SecretStoreError` types.
- Use dependencies that fit the licence policy in `deny.toml`.
- Tests must not read or write the real operating system credential store.
- Secret values must never appear in logs, errors or debug output.

## Approaches

1. OS credential store only (chosen): use `keyring-core` with the maintained
   native store crate for each platform. Small scope, matches the trait
   contract, and needs no custom security code.
2. Encrypted file with an OS keyring master key: rejected for this slice. It
   adds file locking, atomic writes, corruption and rollback handling, and a
   format to migrate.
3. Encrypted file with a user passphrase: rejected for this slice. It needs an
   unlock prompt and passphrase lifecycle that no client has yet.

A plain file with mode `0600` is not acceptable because it is not an
OS-protected store.

## Dependency choice

Use `keyring-core` 1.1 and the native store crates directly instead of the
all-in-one `keyring` crate:

- `keyring-core` 1.1 provides the store and entry traits and the in-memory mock
  store. It has no platform store of its own.
- `apple-native-keyring-store` 1.0 with feature `keychain` on macOS. The
  `protected` feature needs a signed app with an entitlement and does not fit a
  terminal app.
- `windows-native-keyring-store` 1.1 with default features disabled on Windows.
  The default `search` feature adds a `regex` dependency that this backend does
  not use.
- `zbus-secret-service-keyring-store` 1.0 with feature `crypto-rust` on Linux
  and other supported Unix targets. This is the synchronous store and needs no
  async runtime feature.

Only the target platform store is compiled. Versions are pinned in
`Cargo.lock`, and a dependency check must pass before commit.

The all-in-one `keyring` 4.x wrapper installs the platform store through one
global lazy value, so tests cannot inject a mock store without touching global
state. The older `keyring` 3.x line uses an older major version and a global
default credential builder for tests. Using `keyring-core` directly lets one
`OsSecretStore` instance own its store handle. Each test can then create its
own mock store.

## Design

- Add `OsSecretStore` in the security crate. It holds
  `Arc<keyring_core::CredentialStore>`, a mutex that serializes calls, and the
  constant service name `AetherMail AI`. The mutex is needed because some OS
  stores do not handle concurrent access to one entry reliably.
- Construct the platform store at `OsSecretStore::new()` with the target store
  crate: Keychain on macOS, Credential Manager on Windows and Secret Service on
  Linux and supported Unix targets. Other targets return
  `SecretStoreError::Unavailable`.
- Use `keyring_core::Entry::new_in_store(&store, SERVICE_NAME, id.as_str())` for
  each operation. `SecretId.as_str()` is the credential user name. Each ID maps
  to one entry under the service name.
- `set` stores or replaces the password value from `SecretValue::expose()`.
- `get` returns `Ok(None)` for a missing entry and wraps a found value in
  `SecretValue`.
- `delete` treats a missing entry as success.
- Map errors with one private helper. Do not include the attached keyring error
  payload in the result, because it may contain platform text or retrieved
  bytes.

| Keyring error | Result |
| --- | --- |
| `NoEntry` on `get` | `Ok(None)` |
| `NoEntry` on `delete` | `Ok(())` |
| `NoEntry` on `set` or store creation | `Backend` with fixed text |
| `NoStorageAccess` | `Denied` with fixed text |
| `NoDefaultStore`, `NotSupportedByStore` | `Unavailable` with fixed text |
| `PlatformFailure`, `BadEncoding`, `BadDataFormat`, `BadStoreFormat`, `TooLong`, `Invalid`, `Ambiguous` and future variants | `Backend` with fixed text |

## Test setup

- Add a private `#[cfg(test)]` constructor that takes an
  `Arc<keyring_core::CredentialStore>`.
- Each test creates its own `keyring_core::mock::Store::new()` and injects it
  through that constructor. Tests do not call `set_default_store`, so they share
  no global state and can run in parallel.
- No test calls `OsSecretStore::new()`. No test can reach the real OS keyring.
- Mock-store tests cover set, get, overwrite, delete, get missing, delete
  missing and separation between two IDs.
- Mapping tests pass errors with a marker string in their payload and check
  that no result contains the marker. This checks fixed messages and prevents
  secret or platform text leakage.
- Update the security crate docs, security controls table, architecture status
  and changelog. Keep the CLI unwired and do not wire the store into core
  startup.
