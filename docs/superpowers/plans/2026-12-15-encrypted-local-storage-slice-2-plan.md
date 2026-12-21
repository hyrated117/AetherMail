# Encrypted Local Storage Slice 2 Key Contract and Metadata Implementation Plan

Status: Approved by the Project Owner (@hyrated117) on 2026-12-15 and
implemented in the `security` crate. This plan defines the key contract that
slice 3 needs and the key identifier and audit metadata that the design rollout
assigns to slice 2. It does not authorize changes to storage, core, CLI, notices
or any other slice 3 entry gate.

Date: 2026-12-15

Design:
`docs/superpowers/specs/2026-12-15-encrypted-local-storage-design.md`

## Goal

Add one database key contract in the `security` crate:

- one key type for the 32-byte SQLCipher key;
- generation from operating-system random bytes;
- strict versioned text encoding for `SecretValue`;
- zeroizing owned key buffers and secret text buffers;
- one test-only fixed-key path for storage tests;
- clear limits on what zeroization does and does not protect;
- one key identifier type, its `SecretId` derivation and safe file checks;
- the new audit action names for key failure and migration states.

The key contract is consumed by slice 3. The key identifier and audit action
names are consumed by later startup and migration wiring. This slice does not
open SQLite, read the real OS credential store, wire startup or change the
user-visible store. The store remains plaintext until slice 4.

## Entry conditions

- The encrypted local storage design note is approved, including the slice 3
  plaintext exceptions.
- Maintainers approve this plan before implementation starts.
- Slice 3 entry gates stay separate. This key contract does not approve the
  licence and notice decisions, the OpenSSL provider review, native macOS and
  Windows runs or the slice 2 merge gate itself.

Slice 2 can be implemented before the remaining slice 3 gates pass because it
does not change `storage`, `core`, `cli`, `rusqlite` or SQLCipher files. Slice 3
must not start until this contract is merged and every slice 3 entry gate is
recorded.

## Scope

In scope:

- add a database key type and fixed error type in `aethermail-security`;
- generate 32 random bytes with `getrandom 0.4`;
- encode and decode the `v1:<64 lowercase hex characters>` key text format;
- clear owned key bytes and owned secret text on drop with `zeroize 1.9`;
- update `SecretValue` to hold a zeroizing owned string without changing its
  public text-only, redacted contract;
- add a feature-gated fixed-key constructor for tests;
- add a key identifier type, strict `v1:` encoding, `SecretId` derivation and
  safe `storage.key-id` file helpers with fixed errors;
- add the new audit action names without wiring any audit writer;
- add unit tests, feature tests, file tests, mock-store tests and compile-fail
  doctests for forbidden trait exposure;
- update the security crate documentation and the design change records for the
  `SecretValue` zeroization and key contract metadata.

Out of scope:

- no SQLCipher feature change, keyed open path, cipher pragma, `temp_store`,
  file lock or at-rest test in `storage`;
- no `storage.key-id` file use by `storage` or `core`, and no startup creation
  or missing-file lifecycle wiring;
- no core audit writes or migration flow;
- no core startup wiring, `SecretStore` call, CLI command or migration flow;
- no key rotation, backup, recovery phrase, key export or user passphrase;
- no new key format or second key type;
- no real OS credential store use in tests;
- no change to `deny.toml`, `NOTICE`, `THIRD_PARTY_NOTICES.md`, release files or
  slice 3 review documents;
- no claim that local storage is encrypted.

The design rollout assigns the key identifier file checks and new audit action
names to slice 2. Slice 3 does not consume them and must not call the file
helpers or write audit events. They stay unwired until slice 4 startup or slice
5 migration uses them.

## Current state

- `security/src/secret.rs` has `SecretValue(String)`. It is text-only and
  redacted from debug output, but it does not clear its string buffer on drop.
- `security` has no database key type, generation helper or versioned key
  encoding.
- `getrandom 0.4.4` and `zeroize 1.9.2` are already in `Cargo.lock` through
  existing dependencies. Both have allowed licences:
  `MIT OR Apache-2.0` and `Apache-2.0 OR MIT`.
- `security/src/audit.rs` has five audit actions: `AppStarted`,
  `StorageOpened`, `StorageRead`, `StorageWrite` and `StorageDenied`.
- `security` has no key identifier type, `storage.key-id` file helper or
  `SecretId` derivation yet.
- `storage/Cargo.toml` does not depend on `aethermail-security` yet. Slice 3
  adds that dependency and enables the test-key feature in its test builds.

## Key contract

### Types and module

Add `security/src/key.rs` and re-export the public types from
`security/src/lib.rs`.

Public contract:

```rust
pub struct DatabaseKey(/* private Zeroizing<[u8; 32]> */);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyError {
    GenerationFailed,
    InvalidFormat,
    InvalidKeyIdPath,
    KeyIdIoFailed,
}

impl DatabaseKey {
    pub fn generate() -> Result<Self, KeyError>;
    pub fn decode(value: &SecretValue) -> Result<Self, KeyError>;
    pub fn encode(&self) -> SecretValue;
    pub fn expose_for_storage(&self) -> &[u8; 32];

    #[cfg(any(test, feature = "test-keys"))]
    pub fn from_fixed_bytes_for_tests(bytes: [u8; 32]) -> Self;
}
```

Keep the field private. Do not implement `Clone`, `Copy`, `Debug`, `Display`,
`Serialize`, `Deserialize`, `AsRef` or `Deref` for `DatabaseKey`. Do not add
another public constructor in normal production builds. The only production
ways to obtain a key are `generate` and `decode`.

`expose_for_storage` returns a borrowed fixed-size array for the storage open
path only. Its documentation must say that callers must copy the bytes into
their own zeroizing buffer and must not log, format or retain the slice. Do not
add a generic byte accessor, `to_vec`, hex helper or other raw-key API.

### Generation

`DatabaseKey::generate()` fills the 32-byte key buffer from the operating
system random source with `getrandom::fill`.

- Fill directly into the zeroizing buffer, or clear a scratch buffer on every
  path.
- On an OS random failure, clear the buffer and return fixed
  `KeyError::GenerationFailed`. Do not expose the raw error or source.
- Do not retry with a weaker source.
- Do not use time, process IDs, addresses, UUIDs or constant bytes as key
  material.
- Generate one 32-byte key. Do not derive it from a user passphrase.

Use a private helper for the failure test, for example a function that accepts
a filler callback. `generate()` passes `getrandom::fill`; the test passes a
callback that returns an error. The helper must not be public.

### Versioned encoding

The only accepted key text format is:

```text
v1:<64 lowercase hex characters>
```

Rules:

- The total length is exactly 67 ASCII bytes: three bytes for `v1:`, then 64
  lowercase hex digits.
- Only `0` to `9` and `a` to `f` are valid after the prefix.
- `encode` always emits lowercase hex with no spaces and one line.
- `decode` is strict. Reject an unknown or missing prefix, uppercase hex, a
  wrong length, whitespace, newlines, `0x`, non-ASCII text and any non-hex
  character with fixed `KeyError::InvalidFormat`.
- Do not accept `v2`, an empty prefix, a partial key or a longer key.
- `decode` takes `&SecretValue`, not an unrestricted text argument. The
  `SecretValue` type stays text-only and redacted.
- Parse directly into the zeroizing 32-byte buffer. On any failure, drop and
  clear the partial buffer automatically. Do not build an intermediate decoded
  `String`.
- `encode` builds one `Zeroizing<String>` with capacity 67 and moves it into
  `SecretValue`. Do not use `format!`, a hex helper crate or another plain
  `String` copy that is left unzeroized.
- No error or debug output contains the key text, a prefix of the key text or a
  test key marker.

### Zeroizing owned buffers

Add `zeroize = { version = "1.9", default-features = false, features = ["alloc"] }`
and `getrandom = "0.4"` as workspace dependencies. Use the existing locked
versions:

- `zeroize 1.9.2`
- `getrandom 0.4.4`

No package version changes are needed. Confirm `Cargo.lock` only adds the new
dependency edges for `aethermail-security`, and confirm `cargo deny check`
passes without changing `deny.toml`. Stop if a new package, version or licence
appears.

`DatabaseKey` stores its bytes in a `Zeroizing<[u8; 32]>` field. The field
clears on drop. Do not add a plain `[u8; 32]` field beside it.

Update `SecretValue` in `security/src/secret.rs` to hold
`Zeroizing<String>` instead of `String`:

- Keep `SecretValue::new`, `expose`, redacted `Debug`, `Clone`, equality and the
  existing non-serializable contract.
- `SecretValue::new` moves the input string into the zeroizing wrapper without
  making a second owned copy.
- A clone owns its own zeroizing buffer and clears it on drop.
- `OsSecretStore` and mock-store tests must keep their current behavior.
- Update the `SecretValue` documentation. State that the owned Rust string
  buffer clears on drop. State that copies made by an OS backend, platform
  library, allocator, swap, hibernation, core dump or crash dump are not
  covered. Do not claim full memory protection or protection from a compromised
  user session.
- Add a short change-record note to
  `docs/superpowers/specs/2026-12-15-os-secret-store-design.md` that slice 2
  adds owned-buffer zeroization for `SecretValue` while the old limit for
  external copies stays true.

The key contract does not protect the key after it is passed to SQLCipher.
Slice 3 still clears its 67-byte BLOB literal buffer after the key call. Slice 3
still records its separate SQLCipher memory review and
`cipher_memory_security` decision.

### Error type

`KeyError` has fixed variants and fixed text only:

- `GenerationFailed` displays `database key generation failed`;
- `InvalidFormat` displays `database key storage format is invalid`;
- `InvalidKeyIdPath` displays `storage key identifier path is invalid`;
- `KeyIdIoFailed` displays `storage key identifier file failed`.

Do not store a raw `getrandom::Error`, string, path, key text, key identifier or
source error in `KeyError`. Implement `Display` and `std::error::Error` with
`source()` returning `None`. The debug output contains only the variant name.
The key identifier file helpers use these fixed errors and never include a path,
key identifier or raw OS error text.

### Test-key path

Add this feature to `security/Cargo.toml`:

```toml
[features]
test-keys = []
```

The fixed constructor is available only with `cfg(any(test, feature = "test-keys"))`:

```rust
#[cfg(any(test, feature = "test-keys"))]
pub fn from_fixed_bytes_for_tests(bytes: [u8; 32]) -> Self;
```

Rules:

- Copy the supplied bytes into `Zeroizing<[u8; 32]>` and return the key. The
  caller keeps ownership of the input test constant; this is test-only data.
- The method must not be a production raw-key constructor. Do not expose it in
  normal builds without the feature.
- Document it as test-only. Use only fixed non-production keys in tests.
- Add no feature flag that exposes `expose_for_storage` differently and no
  other test-only constructor.
- Slice 3 will enable the feature only in `storage` dev-dependencies:

  ```toml
  [dev-dependencies]
  aethermail-security = { workspace = true, features = ["test-keys"] }
  ```

- Do not put `test-keys` in workspace default features or in `core` or `cli`
  dependencies.
- Add a check that the normal release tree does not contain
  `aethermail-security` feature `test-keys`. For example, inspect
  `cargo tree --locked -p aethermail-cli --edges normal -e features` and fail
  if that feature appears. The release build must compile without it.
- Slice 3 integration tests in `storage/tests/` use
  `DatabaseKey::from_fixed_bytes_for_tests`. Storage unit tests inside
  `storage/src/` may use the same constructor through the test feature or the
  shared crate dev setup. Do not add a second fixed-key helper in storage.
- A `security` integration test that uses this constructor starts with
  `#![cfg(feature = "test-keys")]` so default `cargo test -p aethermail-security`
  does not try to compile the test-only call. Run a separate feature test.

## Key identifier and audit metadata

### Storage key identifier

Add the metadata contract required by the design rollout in
`security/src/key.rs`:

```rust
pub const STORAGE_KEY_ID_FILE_NAME: &str = "storage.key-id";

pub struct StorageKeyId([u8; 16]);

impl StorageKeyId {
    pub fn generate() -> Result<Self, KeyError>;
    pub fn decode(value: &str) -> Result<Self, KeyError>;
    pub fn encode(&self) -> String;
    pub fn secret_id(&self) -> SecretId;
}

pub fn read_storage_key_id(path: &Path) -> Result<Option<StorageKeyId>, KeyError>;
pub fn create_storage_key_id(path: &Path, id: &StorageKeyId) -> Result<(), KeyError>;
```

`StorageKeyId` is not secret. Still keep the field private and do not add
`Display` or `Debug` output so identifiers do not leak into logs or errors by
accident. It may derive `Clone`, `PartialEq` and `Eq` for tests and callers.

Rules:

- `generate` fills 16 bytes from `getrandom::fill` and returns fixed
  `KeyError::GenerationFailed` on failure. Do not fall back to time, process
  IDs, addresses or UUIDs.
- The identifier text is exactly `v1:<32 lowercase hex characters>`, 35 ASCII
  bytes with no trailing newline.
- `decode` is strict: reject unknown or missing prefix, uppercase hex, wrong
  length, whitespace, newlines, non-ASCII text and non-hex characters with
  fixed `KeyError::InvalidFormat`.
- `encode` emits lowercase hex and no newline. The identifier is not secret,
  so a plain returned `String` is acceptable. Do not use it in errors or logs.
- `secret_id` returns `SecretId` for
  `storage.sqlite.<32 lowercase hex characters>.key`. Use the 32 hex characters
  without the `v1:` prefix because `SecretId` does not allow `:`. The result is
  51 bytes and contains only allowed `SecretId` characters. The existing
  `AetherMail AI` service name stays in `OsSecretStore` and is not repeated
  here.
- `read_storage_key_id(path)` returns `Ok(None)` only when the path is missing.
  For an existing path, reject a symbolic link or non-regular file with fixed
  `KeyError::InvalidKeyIdPath`. On Unix, tighten an existing regular file to
  mode `0600` through the opened file handle before reading. Read at most the
  exact identifier length and decode it. Do not create, replace or rewrite the
  identifier file on this path.
- `create_storage_key_id(path, id)` creates a new file with create-new
  semantics and mode `0600` on Unix. Never truncate, overwrite or recreate an
  existing path. Reject an existing file, symbolic link or non-regular path
  with fixed `KeyError::InvalidKeyIdPath`. Write the exact 35 bytes. If the
  call created the file and then fails to write, remove only the file created by
  this call. Map OS failures to fixed `KeyError::KeyIdIoFailed` without raw OS
  text or a path.
- `read_storage_key_id` and `create_storage_key_id` check the identifier path
  only. Existing data directory path checks stay with `storage` or `core`.
- `read_storage_key_id` and `create_storage_key_id` never log the path or
  identifier. They open no SQLite file. Slice 4 core chooses when to read or
  create based on database state; existing encrypted storage with a missing
  identifier must fail closed there and must not call create.
- Add tests using temporary directories only. Do not use a real data directory.

### SecretId and mock-store check

Add a test with the existing mock `SecretStore` from `OsSecretStore::with_store`
that:

1. derives a `SecretId` from a fixed `StorageKeyId`;
2. encodes a fixed `DatabaseKey` to `SecretValue`;
3. stores it with `SecretStore::set`;
4. loads it with `SecretStore::get` and returns `None` for a missing identifier;
5. decodes the loaded value with `DatabaseKey::decode` and checks the same key
   bytes.

This check uses the in-memory mock store only. It never calls
`OsSecretStore::new` and never touches the real OS credential store.

### Audit action names

Add these variants to `AuditAction` in `security/src/audit.rs`:

| Variant | Stable text |
| --- | --- |
| `KeyFailure` | `key_failure` |
| `MigrationBlocked` | `migration_blocked` |
| `MigrationStarted` | `migration_started` |
| `MigrationCompleted` | `migration_completed` |
| `MigrationFailed` | `migration_failed` |

- Add each variant to `as_str`, `Display` and `Serialize`/`Deserialize` through
  the existing `rename_all = "snake_case"` rule.
- Keep the existing five actions and their text unchanged.
- Add tests for the stable text, display and JSON round trip.
- Do not add a caller, core audit event or CLI output for these variants in this
  slice.
- Document that future detail text contains only format version, schema
  version, counts and outcomes. It must never contain a key, key identifier,
  message content, search terms or full path.

## Steps

### Step 1: Add the existing locked dependencies

1. Add `getrandom = "0.4"` and
   `zeroize = { version = "1.9", default-features = false, features = ["alloc"] }`
   to root workspace dependencies.
2. Add both as workspace dependencies in `security/Cargo.toml`.
3. Run `cargo check -p aethermail-security --locked` and confirm only the
   existing `getrandom 0.4.4` and `zeroize 1.9.2` packages are used.
4. Run `cargo deny check`. It must pass without a `deny.toml` change.
5. Stop if any new package, version or licence appears.

### Step 2: Change `SecretValue` to zeroizing owned text

1. Change the private field to `Zeroizing<String>`.
2. Preserve `new`, `expose`, redacted `Debug`, `Clone`, equality and all current
   callers.
3. Check that construction and cloning do not create a plain long-lived string
   copy.
4. Update the docs in `security/src/secret.rs` with the owned-buffer zeroization
   rule and its limits.
5. Add the change-record note to the OS secret-store design note.
6. Keep all existing mock-store tests passing. Do not call the real OS store in
   any test.

### Step 3: Add `DatabaseKey` and `KeyError`

1. Add `security/src/key.rs` with the private key tuple struct and fixed error
   type.
2. Implement `generate` with `getrandom::fill` and the private failure helper.
3. Implement `encode` and `decode` with the exact 67-byte `v1:` format.
4. Implement `expose_for_storage` with a doc comment that restricts use to the
   storage open path.
5. Implement no forbidden traits and no raw-key helper methods.
6. Add `pub mod key;` and re-export `DatabaseKey` and `KeyError` in
   `security/src/lib.rs`.
7. Update crate-level docs to list the key contract. Do not say storage is
   encrypted and do not mention core or CLI wiring as implemented.

### Step 4: Add key identifier metadata and audit action names

1. Add `StorageKeyId`, its strict `v1:` encoding and generation, the `SecretId`
   derivation and fixed error variants in `security/src/key.rs`.
2. Add `read_storage_key_id` and `create_storage_key_id` with symlink,
   regular-file, Unix `0600`, create-new and no-overwrite checks.
3. Re-export `StorageKeyId`, `STORAGE_KEY_ID_FILE_NAME` and the file helpers from
   `security/src/lib.rs`.
4. Add the five `AuditAction` variants and their stable text mapping.
5. Keep `storage`, `core` and `cli` unwired. Do not call the file helpers or
   append any new audit event.
6. Add the identifier, file and audit tests listed in Step 6.

### Step 5: Add the test-key feature

1. Add `test-keys = []` to `security/Cargo.toml`.
2. Add `from_fixed_bytes_for_tests` under
   `#[cfg(any(test, feature = "test-keys"))]`.
3. Document that storage tests will enable the feature in dev-dependencies in
   slice 3.
4. Add a check for feature leakage into the normal release tree.

### Step 6: Add tests and doctests

Add unit tests in `security/src/key.rs` and `security/src/secret.rs`, plus one
integration test in `security/tests/key_contract.rs` if the public API needs
separate coverage.

Required tests:

- **Generation:** a generated key exposes 32 bytes; two generated keys are not
  equal; the failure helper returns fixed `KeyError::GenerationFailed` and no
  key text.
- **Fixed vector:** test bytes `00 01 02 ... 1f` encode to
  `v1:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f`.
- **Round trip:** encode then decode returns the same 32 bytes; decode of the
  encoded fixed vector returns the same fixed bytes.
- **Version and length:** reject empty text, missing prefix, `v0:`, `v2:`,
  `V1:`, a 63-character hex body, a 65-character hex body and a key with a
  trailing newline or space.
- **Character rules:** reject uppercase hex, `0x`, non-hex ASCII, embedded NUL
  and non-ASCII Unicode text. Only lowercase `0-9` and `a-f` are accepted.
- **Redaction:** `SecretValue` debug output remains `SecretValue([REDACTED])`;
  encoded key debug output contains no key text; `KeyError` display and debug
  output contain no key text or marker.
- **Fixed test constructor:** only test builds use
  `from_fixed_bytes_for_tests`; test keys are fixed non-production bytes and
  never use the OS credential store.
- **Key identifier generation and encoding:** generated identifiers expose 16
  bytes and encode to 35 ASCII bytes. The fixed vector `00 01 ... 0f` encodes to
  `v1:000102030405060708090a0b0c0d0e0f`. Reject wrong version, length, uppercase
  hex, whitespace, newline, non-hex and non-ASCII text.
- **SecretId derivation:** a fixed identifier derives
  `storage.sqlite.<32 hex>.key`. Check `SecretId::new` accepts the result, the
  length is 51, there is no colon, and the value is stable.
- **Key identifier file checks:** a missing path returns `None`; create writes
  the exact 35 bytes and uses Unix mode `0600`; reading an existing valid file
  reuses it; create never overwrites or truncates an existing file; invalid
  content fails with `InvalidFormat`; a symbolic link fails with
  `InvalidKeyIdPath` on Unix; a directory or other non-regular path fails on all
  platforms. Errors contain no path, identifier or raw OS text.
- **Audit action names:** the five new variants map to the exact stable text,
  display correctly and round-trip through JSON. Existing action text stays
  unchanged.
- **Mock store compatibility:** existing `OsSecretStore` mock tests still pass
  after the `SecretValue` change, including redaction and set/get/delete. Add
  the key identifier and encoded key round trip through the mock store described
  in the key identifier section.
- **Trait limits:** add compile-fail doctests or equivalent compile checks that
  `DatabaseKey` cannot use `Debug`, `Display` or `Serialize`. Check by review
  and test that it is not `Clone` or `Copy`.
- **No unsafe:** the workspace keeps `unsafe_code = "forbid"` and the crate
  keeps `#![forbid(unsafe_code)]`. Do not inspect freed memory or add unsafe
  memory tests. Zeroization is provided by the `zeroize` crate and the field
  design; state that limit honestly.

Run these checks during implementation:

```sh
cargo test -p aethermail-security --locked
cargo test -p aethermail-security --features test-keys --locked
cargo test --doc -p aethermail-security --locked
cargo clippy -p aethermail-security --all-targets --locked -- -D warnings
cargo test --workspace --all-targets --locked
cargo deny check
```

Also confirm that `cargo tree --locked -p aethermail-cli --edges normal -e features`
shows no `test-keys` feature on `aethermail-security`.

### Step 7: Docs and handoff to slice 3

1. Update crate docs in `security/src/lib.rs`, `security/src/secret.rs`,
   `security/src/key.rs` and `security/src/audit.rs`.
2. Update the short change-record note in the OS secret-store design note for
   `SecretValue` zeroization.
3. Add a change-record note to the encrypted storage design note for the chosen
   zeroizing key path, the `DatabaseKey` and `StorageKeyId` names and the new
   audit action names. Do not change the other gates or status.
4. Leave `README.md`, `ROADMAP.md`, `docs/security/controls.md`,
   `docs/architecture/overview.md`, storage docs and release files unchanged
   about encryption. Do not call the store encrypted.
5. Record the exact public API in the change description or handoff for slice 3:
   `DatabaseKey`, `KeyError`, `generate`, `decode`, `encode`,
   `expose_for_storage` and the feature-gated `from_fixed_bytes_for_tests`.
   Record `StorageKeyId`, its file helpers and the new `AuditAction` variants as
   metadata for later slices, not slice 3.
6. Do not change `storage/`, `core/`, `cli/`, `Cargo.lock` dependency versions
   beyond the two direct edges, `deny.toml`, `NOTICE` or review packets.
7. Commit only after approval. The commit must include DCO sign-off and the
   project style if requested by the user.

## Slice 3 consumption contract

Slice 3 may rely on this merged contract:

- `DatabaseKey` holds exactly 32 key bytes.
- `DatabaseKey::generate()` uses OS random bytes and returns a fixed error on
  failure.
- `DatabaseKey::decode(&SecretValue)` accepts only strict `v1:` text with 64
  lowercase hex characters.
- `DatabaseKey::encode()` returns a redacted, zeroizing `SecretValue` in the
  same `v1:` format.
- `DatabaseKey::expose_for_storage()` is the only raw-byte accessor and is for
  the storage open path only. Slice 3 adds a repository check over production
  Rust files that no crate except the storage keyed open setup calls it.
- `Database::open_encrypted(path, key: &DatabaseKey)` takes a borrowed key. It
  uses `expose_for_storage()` only during open setup and does not clone, copy
  into a long-lived field or format the key.
- The workspace `zeroize` dependency is available to `storage` in slice 3. Use
  a fixed `Zeroizing<[u8; 67]>` buffer for the BLOB literal. Do not use a
  `String`, `format!`, `Display` or `Debug` path that can expose the key.
- Write the literal as `x'<64 lowercase hex characters>'`, pass it with
  `Connection::key(Some("main"), literal.as_slice(), false)`, and clear the
  literal buffer after the call and on every error path.
- `storage` tests use `DatabaseKey::from_fixed_bytes_for_tests` with the
  `test-keys` feature enabled only in dev-dependencies.
- Slice 3 must not add a second key type, another encoding or another test-key
  constructor.
- Slice 3 must not call the `storage.key-id` file helpers or write the new
  audit actions. They are metadata for slice 4 and slice 5.
- `KeyError` is mapped to a fixed public error by the caller. Do not show raw
  key format, key identifier or file details to users.
- Slice 3's `cipher_memory_security` decision and full memory review stay
  separate.

## Stop conditions

Stop and report before merging if any of these occurs:

- a new package, package version or licence appears, or `cargo deny check`
  fails;
- the `SecretValue` change breaks the OS secret-store mock tests, exposes key
  text in debug output or changes the `SecretStore` public contract in an
  unapproved way;
- `DatabaseKey` needs `Clone`, `Copy`, `Debug`, `Display`, `Serialize`,
  `Deserialize`, `AsRef` or `Deref` in production code;
- any code path accepts a key format other than strict `v1:` plus 64 lowercase
  hex characters;
- a key identifier file helper overwrites, truncates or recreates an existing
  file, accepts a symbolic link or non-regular path, skips Unix mode `0600`, or
  puts a path or identifier in an error;
- the derived `SecretId` contains a colon, fails `SecretId::new` or differs from
  `storage.sqlite.<32 hex>.key`;
- audit action names change, existing action text changes, or this slice wires
  a core audit writer;
- a fixed test key or raw key constructor leaks into the normal build or
  release dependency tree;
- any production caller outside the storage keyed open setup uses
  `expose_for_storage`;
- zeroization would need unsafe code or an unsafe memory test;
- any change touches `storage`, `core`, `cli`, the dependency feature, notices
  or another gate;
- the plan is not approved or maintainers do not accept the stated zeroization
  limits.

## What this plan does not do

- It does not add storage encryption, SQLite open changes or startup wiring.
- It does not start slice 3 or mark any slice 3 entry gate approved.
- It does not open a database, use the real OS credential store or change
  storage behavior.
- It does not wire the key identifier helpers or audit actions into storage,
  core startup, the CLI or the migration flow.
- It does not change the OS secret-store runtime backend or call the real OS
  credential store in tests.
