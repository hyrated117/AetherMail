# Encrypted Local Storage Design

Status: Approved design record. The design and the slice 3 amendment are
approved by the Project Owner (@hyrated117) on 2026-12-15. This note does not
implement encryption or migration. The SQLite store stays plaintext until the
controls exist, tests pass and an implementation plan is approved and complete.
Do not call the store encrypted before then.

- 2026-12-15: Approved by the Project Owner (@hyrated117). The slice 3 amendment
  records the two temporary plaintext exceptions in “Encryption boundary and
  storage behavior”. Slice 4 removes the startup exception. Slice 5 removes the
  test-helper exception.
- 2026-12-15: Slice 2 key contract approved and implemented in the `security`
  crate. It adds the database key type, key identifier metadata, zeroizing
  secret text and key and migration audit action names. Storage and startup stay
  unwired.

## Intent

Encrypt the local SQLite message store at rest and provide a safe migration
from the current plaintext store. The design keeps the existing layer
boundaries, policy, audit and safe mode. It uses maintained encryption code
and the operating-system credential store instead of custom cryptography.

## Goals

- Encrypt the database, the FTS5 search index and all SQLite sidecar files on
  disk.
- Keep the database key in the operating-system credential store through the
  existing `SecretStore` contract. Never store the key in a file or code.
- Fail closed when the key, credential store or data format is missing, wrong
  or unknown. Do not fall back to plaintext.
- Migrate an existing plaintext database only after explicit user
  confirmation. Verify the copy before it becomes active.
- Remove the old plaintext database only after the encrypted copy is verified.
- Keep all storage operations under the existing core guard, policy and audit.
- Keep the CLI and future clients thin. They never open SQLite or the OS
  credential store directly.
- Preserve existing account scoping, pagination, search, migrations, sidecar
  permission checks and symlink checks.
- Test with a mock secret store. Never touch the real OS credential store in
  tests.

## Non-goals

- No encryption of the audit log, exports, backups or files the user copies.
- No encryption of attachments, drafts or other future data categories before
  they exist.
- No transport encryption, PGP or end-to-end encryption claim. Those are
  separate controls.
- No user passphrase, recovery phrase, key backup, key export or key rotation
  command in the first slice.
- No per-account keys in the first slice. One key protects one local store.
- No new workspace crate, custom cipher or custom SQLite VFS.
- No automatic migration during startup. No silent write to a plaintext store.
- No promise of physical erasure from backups, snapshots, SSDs, filesystem
  free space or user copies.
- No implementation of the future CLI migration command until an approved
  plan exists.

## Constraints

- Follow Architecture Freeze v1.0. Implementation stays inside `security`,
  `storage`, `core` and `cli`.
- No new `unsafe` code.
- New dependencies must pass `cargo deny check` and the release supply-chain
  checks. The licence policy must be updated only after review.
- SQLCipher Community Edition uses a BSD-3-Clause licence. The current
  `deny.toml` allows only Apache-2.0, MIT and Unicode-3.0. The implementation
  plan must approve this licence, add required third-party notices and review
  the OpenSSL provider before code is merged.
- The workspace minimum Rust version is 1.94.0 (updated from 1.89 on
  2026-12-25).
- Key values, message content and search terms must never appear in audit
  details, error messages or debug output.
- Safe mode keeps priority. It must not read the key, create files, take the
  storage lock or open the database.
- The database remains plaintext in the code and docs until each slice is
  implemented and verified.

## Approaches

1. **Page-level encryption with SQLCipher through `rusqlite` (chosen).**
   SQLCipher is a SQLite fork with database file encryption. It encrypts pages,
   indexes, FTS5 shadow tables, WAL and journal files. Existing SQL, triggers,
   migrations and queries keep working. The cipher code is maintained outside
   this project. The cost is a larger dependency, a licence policy change and
   cross-platform build checks.
2. **Field-level or body-only encryption in the storage crate.** Rejected.
   Account, folder, sender, recipient, subject and timestamp values would stay
   plaintext. FTS5 search would need a new index design and could leak search
   terms or miss matches. Every new column could forget encryption.
3. **A custom encrypted file container or SQLite VFS.** Rejected. It needs
   custom cryptography or `unsafe` code, random-access handling and recovery
   logic. It adds risk without adding protection over SQLCipher.
4. **Rely on OS full-disk encryption only.** Rejected as the only control.
   Full-disk encryption helps, but it does not protect copied database files,
   backups, synced folders, other user accounts or systems with it disabled.
   It stays a useful separate layer.

## Design

### Ownership and flow

- `security` owns the database key contract: key generation, versioned text
  encoding, a redacting and zeroizing key wrapper, and the existing
  `SecretStore` access. It does not open SQLite files.
- `storage` owns SQLCipher setup, encrypted open, pinned cipher settings,
  file layout, locking, schema migrations, data copy and verification. It
  receives a key at open time. It does not read the OS credential store, make
  policy decisions or write audit events.
- `core` owns startup and migration flow: state detection, key lookup through
  a `SecretStore` handle, policy checks, audit events and fixed errors.
  Production code uses `OsSecretStore`. Tests inject a mock store.
- `cli` adds only thin commands over the core migration API in a later slice.
  It never loads a key or opens the database.

### Cipher and build choice

- Use SQLCipher through the existing `rusqlite` dependency and a bundled
  SQLCipher build. Prefer the bundled OpenSSL provider
  (`bundled-sqlcipher-vendored-openssl` if the pinned version still supports
  it) so release builds do not depend on system libraries. Verify the exact
  feature, FTS5 support, build time and binary size on Linux, macOS and
  Windows before approval.
- Do not use the `sqlcipher` system-library feature for releases. It makes
  builds depend on local library versions.
- Pin the SQLCipher version and use its documented format settings. Do not
  invent key derivation or tune cipher parameters by hand. Tests assert the
  cipher version and format settings so a library change cannot silently
  change the file format.
- Store a random 256-bit key, not a user passphrase. Provide the key to
  SQLCipher through the narrowest key API that `rusqlite` exposes. Never build
  a logged SQL string with the key. Never put the key in an error, panic
  message or debug output.
- Do not enable a plaintext database header. Keep the default encrypted
  format so the file does not show the SQLite magic text or schema metadata.
- Verify the bundled build does not use file-based temporary stores. Set
  `temp_store = MEMORY` on storage connections. This keeps sort and FTS5
  temporary data in memory. If an operation cannot fit or fails, return a
  fixed error; do not fall back to file temporary storage. State this memory
  trade-off in user docs when implemented.
- Review SQLCipher memory options and zeroize key buffers. Do not claim that
  memory is protected from a compromised user session.

### Key identity and storage

- Each data directory gets one random 128-bit key identifier. Store it as
  `v1:<32 lowercase hex characters>` in a file named `storage.key-id` next to
  the database.
- The identifier file is not secret. It still uses mode `0600` on Unix, is
  created with create-new semantics and rejects symlinks or non-regular files.
  It prevents two data directories from sharing one key and one deletion
  action from breaking another store.
- Derive the `SecretId` from the identifier: `storage.sqlite.<id>.key` under
  the existing `AetherMail AI` service name. This fits the `SecretId` character
  and length rules.
- Encode the key for `SecretValue` as `v1:<64 lowercase hex characters>`. Decode
  strictly. Reject unknown prefixes, wrong lengths and non-hex text. The
  `SecretValue` type stays text-only and redacted.
- Generate the key from operating-system random bytes through a maintained
  crate. Do not use time, process IDs, addresses or UUIDs as key material.
- Wrap key bytes in a small key type with no `Debug`, `Display` or `Serialize`
  output. Zeroize memory on drop where the chosen crate supports it. Expose
  bytes only to the storage open function. After the slice 2 key contract,
  `SecretValue` owns a zeroizing `String` buffer. Copies held by an OS backend,
  platform library, allocator, swap, hibernation, core dump or crash dump are
  still outside the guarantee. Do not claim full memory zeroization.
- No recovery phrase, recovery key or key backup exists in this slice. If the
  OS credential entry is lost, the encrypted database cannot be opened. The
  migration warning, README and security docs must say this clearly. The OS may
  back up or sync its credential store; do not claim device-bound storage.

### Key lifecycle

| State | Action |
| --- | --- |
| Database missing | After checking that no migration artifacts exist, ensure `storage.key-id` exists and create it if missing. Ensure a key exists in the OS store and generate one if missing. Create the encrypted database through a temporary file and rename. |
| Encrypted database exists, key missing | Fail closed with a fixed error. Never generate a replacement key or modify the database. Tell the user to restore the key or backup. |
| Encrypted database exists, identifier missing | Fail closed. Never create a new identifier or key over an existing database. |
| OS store unavailable or access denied | Fail closed with the existing fixed secret-store error. No key file, passphrase or plaintext fallback. |
| Key format or cipher open fails | Fail closed with a fixed error. Do not say if the key is wrong, the file is tampered or the format is unsupported. |

- Never delete a key entry while an encrypted database still exists.
- A database file plus a missing key is not proof that the file is empty or
  safe to replace.
- Key rotation is deferred. A future rotation uses a new key identifier, a new
  verified copy and a swap, not an in-place rekey. Delete the old key only
  after the new database is verified and active.

### Encryption boundary and storage behavior

- SQLCipher encrypts database pages, WAL frames and rollback journal pages.
  All message fields, account IDs, folder names, timestamps, schema data,
  indexes and FTS5 shadow tables are encrypted. The `-shm` file is a transient
  WAL index and does not contain page data; it keeps private permissions and
  is removed with the sidecars when safe.
- Existing file permission checks stay. On Unix, database and sidecar files
  stay at mode `0600`. Symlinked or non-regular paths are still rejected.
  Permission checks are defense in depth, not a substitute for encryption.
- Every production open path requires a key. Do not keep a public unkeyed file
  open helper. Outside the private migration reader and its tests, a plaintext
  open path is allowed only through the two temporary slice 3 exceptions below.
  Every other slice 3 open path requires a key.

  1. **Temporary startup exception.** Until slice 4 wires startup to a key,
     `storage` exposes one temporary public unkeyed file open function,
     `Database::open_legacy_plaintext_for_startup`, for the single core startup
     caller in `core/src/lib.rs`. It is deprecated, has no other caller, applies
     the same path checks, shared `storage.lock`, log control,
     `temp_store = MEMORY` and fixed error rules as the keyed path, and rejects
     a non-empty file without SQLite magic text as unreadable without changing
     it. It does not set a key and does not run cipher format checks. Slice 4
     replaces the core call with the keyed open path and removes this function
     and this exception.

  2. **Temporary test-only exception.** Until slice 5 adds the private migration
     reader, slice 3 unit tests in `storage/src/` may use one private
     `#[cfg(test)]` plaintext-reader compatibility helper. It tests no-write
     reads, separate integrity checks and checkpoints on a plaintext database
     with no key. It is not public, has no production caller and must not be
     used as the migration reader. Slice 5 replaces it with the private
     migration reader and keeps the tests. This exception ends when the
     migration reader is added.

- In-memory test databases use the same keyed open path. Tests that prove
  encryption at rest use real temporary files and inspect the raw bytes.
- Use an operating-system file lock on a file named `storage.lock` in the data
  directory. Create it with mode `0600`, reject symlinks and non-regular
  files, and do not delete it while the app can run. Removing a lock file can
  break coordination between processes. Normal sessions take a shared lock and
  hold it while storage is open. Migration takes an exclusive lock and holds
  it for the full copy and swap. The OS must release the lock when a process
  exits so stale locks do not block recovery. Do not use a PID file.
- A migration cannot safely swap files while another process has the old
  database open. The shared and exclusive lock rule prevents that race.
- Keep the existing schema migrations and `PRAGMA user_version`. The key
  identifier format version and pinned cipher settings are the encryption
  format version. A future cipher setting change needs a version bump and a
  migration plan.
- All existing storage operations and tests must pass through the encrypted
  open path. Do not skip encryption for tests or for an "in memory only" path
  in production code.

### Target startup flow

This changes startup wiring only in a later approved implementation plan. It
is not wired now.

1. Run the existing startup checks: validate config, resolve the data
   directory, read the mode, build policy, open audit and append
   `app_started`.
2. In safe mode, stop before storage. Do not read `storage.key-id`, call the
   credential store, create the lock or touch database files.
3. In standard mode, inspect the data directory layout for migration
   artifacts and symlinks. Fail closed if a migration is incomplete or a
   temporary or backup file is present.
4. Take the shared `storage.lock`. Re-check the layout, then inspect the
   active file header. The SQLite magic text `SQLite format 3\0` marks a
   plaintext store. Treat any other header as encrypted until the keyed open
   succeeds or fails with a fixed error. Do not guess from the file extension.
5. If the active database is plaintext, release the lock and return a fixed
   error that says the store needs migration and names the future migration
   command. Do not open it for normal use and do not change it.
6. If no database exists, ensure the identifier and key exist and create the
   encrypted database through a temporary file and rename.
7. If an encrypted database exists, read its identifier, load the key from the
   injected `SecretStore`, open with SQLCipher and check the key, format and
   schema version. Append `storage_opened` only after the open succeeds.
8. Return fixed startup errors for a plaintext store, incomplete migration,
   storage in use, missing or unavailable key, and unreadable database. Errors
   contain no key, path secret, message content or raw platform error text.
9. Run the requested command through the existing core guard.

- Add audit actions for key failure and migration blocked, started, completed
  and failed in the implementation slice. Details contain format version,
  schema version, counts and outcomes only. They never contain the key,
  message content, search terms or full file paths.
- Follow the audit rule: if a needed audit write fails before a step, do not
  run that step. If a final audit write fails after a swap, report failure and
  recovery guidance, not success.

### Migration from the plaintext store

- Migration is explicit and user-confirmed. Normal startup never migrates
  automatically. Until migration succeeds, standard startup and storage
  commands fail closed with a clear message. Safe mode still starts for
  recovery and inspection of the audit log.
- The future CLI wrapper calls one core migration operation. It shows a dry
  run with message counts by account or folder and warns that the key is held
  only in the OS credential store and that deletion does not guarantee
  physical erasure. It requires explicit confirmation. The core owns policy,
  audit, key access and the file swap. Safe mode denies migration before any
  file or key access.
- Migration uses the existing storage capability (`mail.sync` today) in
  standard mode and keeps the normal guard rule. Do not add a client-side
  policy check or bypass.

#### Preconditions

- Standard mode is active and policy allows storage.
- No migration artifacts exist, except states handled by the recovery table
  below.
- The data directory, database and sidecars pass the existing symlink and
  regular-file checks.
- The plaintext schema version is not newer than this build supports.
- The plaintext database passes an integrity check and a checkpoint succeeds.
- The encryption identifier and key exist, or can be created before any data
  file is changed.
- The exclusive `storage.lock` is held. Another open session blocks migration
  with a clear fixed error.

#### Copy and swap

1. Open the plaintext database only inside the private migration reader,
   using the same SQLCipher build with no key. Slice 1 must verify that this
   build can read the plaintext schema, rows and FTS5. Run an integrity check
   and checkpoint the WAL with truncate mode. Close the plaintext connection.
   If the checkpoint fails or is busy, stop with no changes.
2. Create `aethermail.sqlite.encrypt-tmp` in the data directory with mode
   `0600` and no overwrite of an existing path. Open it with the key. Apply
   the current schema migrations.
3. Copy data in one transaction through the storage schema, not through
   SQLCipher's `sqlcipher_export` helper, so migrations, triggers and the table
   inventory stay in control. For schema version 1, copy the `messages` rows
   with all columns, including `created_at`. Do not copy FTS5 virtual or shadow
   tables by hand. The existing insert triggers rebuild the FTS5 index. Future
   tables must be added to an explicit schema inventory. Migration fails
   closed if the source has an unknown table or the inventory misses a table.
4. Verify the temporary database from disk with the key in a fresh
   connection. Check cipher format, SQLite integrity, FTS5 integrity, schema
   version and row counts. Compare ordered row values for every copied table
   without logging them.
5. Checkpoint and close the temporary database. Remove its sidecars only
   after a clean close. Flush the file and directory where the platform
   supports it.
6. Commit the swap with fixed names:
   - Rename the active plaintext database to `aethermail.sqlite.plaintext-old`.
   - Rename `aethermail.sqlite.encrypt-tmp` to `aethermail.sqlite`.
   - Reopen the active encrypted database with the key and verify it again.
     On failure, remove the active file and restore `plaintext-old`.
   - Delete `aethermail.sqlite.plaintext-old` and any plaintext sidecars.
     Deleting a file does not prove physical erasure. Say so clearly.
7. Append the completion audit event with schema version and counts. If the
   cleanup delete fails, report partial failure and leave the cleanup state
   visible. Do not report success until every step succeeds.
8. On any failure before the swap, keep the plaintext database active and
   usable. Remove the temporary encrypted file. Key identifier and key may
   remain for a safe retry, because they are not secret plaintext data.

#### Crash recovery states

Startup never chooses between two data files. It fails closed when it finds
an artifact state. The migration operation handles only these known states:

| State | Meaning | Migration action |
| --- | --- | --- |
| Plaintext active plus `encrypt-tmp` | Crash while building the copy | Delete the temporary file and retry from the plaintext source. |
| No active database, `plaintext-old` plus `encrypt-tmp` | Crash between the two renames | Restore `plaintext-old` as the active database and delete the temporary file. Report that migration did not complete. |
| Encrypted active plus `plaintext-old` | Crash before cleanup | Verify the active encrypted database with the key. If valid, delete `plaintext-old` and finish. If invalid, remove the active file and restore `plaintext-old`. |
| Any other mix or a symlinked artifact | Unknown state | Fail closed with a fixed recovery error. Do not delete or open an uncertain file automatically. |

- After recovery, lock and permission checks run again before any delete.
- Old plaintext sidecar files are removed only after a successful checkpoint.
- The migration never deletes the OS credential entry. A rollback leaves an
  unused key and identifier in place for the next attempt.

### Errors, policy, audit and safe mode

- Use fixed errors for: plaintext migration needed, migration incomplete,
  storage in use, key missing, key store unavailable, key store denied, and
  storage unreadable. Do not include key material, raw keyring text, SQLite
  error text, message content or full paths.
- Do not tell an attacker whether an unreadable file is a wrong key, tampered
  ciphertext or damage. Keep one fixed unreadable error for these cases.
- Keep `mail.sync` as the storage capability for this slice. Safe mode denies
  it. Do not add a client grant or plugin path.
- Audit actions record outcomes and counts, not content or keys.
- Safe mode never reads the key, creates the lock or opens the database. Key
  failure and migration events are not written in safe mode except the normal
  `storage_denied` guard event when a storage command is requested.

### Compatibility, versioning and limits

- Version the key identifier and key text formats with `v1`. Unknown, newer
  or malformed formats fail closed.
- Pin SQLCipher settings in code and tests. Format changes need a version bump
  and an explicit migration.
- Keep schema migrations separate from encryption format versions. Future
  personal-data tables must update both schema migrations and the migration
  copy inventory. A schema inventory test must fail when a table is missing
  from the inventory.
- Encrypted storage protects data at rest. It does not protect data while the
  app is running, against malware or a keylogger in the same user session,
  against a compromised OS credential store, or against memory dumps, swap,
  hibernation or core dumps.
- The audit log remains unencrypted in this design. It has restricted
  permissions and holds no message bodies, but it can contain account IDs and
  storage details. Encrypting the audit log is a separate future design.
- Exports, backups, copies the user makes and mail on a provider server are
  outside this control. SQLite encryption does not encrypt mail in transit.
- Do not call this end-to-end encryption. Do not call the audit log encrypted.
  Do not claim physical erasure after migration or deletion.

## Testing plan

- **At-rest checks:** create a file-backed encrypted database with known
  marker strings in every message field. Check the raw database file and its
  WAL, shared-memory and journal files, when present, for those markers and
  for the SQLite magic text. Run inserts, updates, deletes, search and
  checkpoints, then check again.
- **Key checks:** first-run creation, missing identifier, missing key,
  unavailable store, denied store, malformed key text, wrong key and cipher
  failure. Check fixed errors and that no key or content appears in errors or
  debug output. Tests use an in-memory mock `SecretStore` only.
- **No plaintext temp files:** set a temporary directory and check that no
  plaintext SQLite file appears during normal operations, sorts and FTS5
  search. Check `temp_store` is `MEMORY` and confirm the build does not use
  file-based temporary stores.
- **Existing storage tests:** run migrations, account scoping, FTS5 search,
  pagination, delete, schema-too-new, private permissions, sidecar permission
  checks, symlink rejection, non-regular rejection and rejection of tampered
  sidecars through the keyed open path.
- **Lock checks:** a shared lock blocks exclusive migration. Dropping the
  guard releases the lock. A lost process does not leave a stale lock that
  blocks the next start. Two normal sessions can share the lock.
- **Safe mode and audit checks:** safe mode does not call the secret store,
  create key files, take the lock or open storage. Audit failure before
  storage or migration stops the action. Failure events contain only fixed
  details and counts.
- **Startup checks:** encrypted first run creates the key and database through
  a temporary file. Standard startup fails closed on a plaintext store. It
  fails closed on an incomplete migration, missing identifier, missing key and
  unreadable file without changing files. Safe mode still starts and records
  `app_started`.
- **Migration checks:** seed a schema version 1 plaintext database with
  multiple accounts, folders, read and unread messages, timestamps and WAL
  writes. Check preview counts, required confirmation, preserved rows and
  `created_at`, FTS5 matches before and after, schema version and cleanup of
  old files. Check no marker strings appear in the new file or its sidecars.
- **Migration failure injection:** fail at key lookup, key store write,
  temporary creation, schema migration, copy, verification, each rename,
  reopen after swap and cleanup delete. Check the recovery state table,
  idempotent retry, rollback keeps plaintext usable and no plaintext remains
  after success. Check a busy exclusive lock, symlinks, tampered sidecars,
  newer schema and an unknown table all fail closed with no modification.
- **Cross-platform checks:** compile and run the storage tests with SQLCipher
  on native Linux, macOS and Windows runners. Cross-target `cargo check` alone
  cannot compile the bundled C and OpenSSL code. Keep the existing security
  crate checks and add native storage checks for slice 3.
- **Documentation checks after implementation:** update the security controls
  table only when the feature is implemented and tested. Update README,
  architecture, changelog and third-party notices. Keep the current
  "unencrypted" text in place until then.

## Rollout slices (not started)

1. **Licence and build spike.** Review the SQLCipher and OpenSSL licences and
   draft the required notices. Verify the bundled SQLCipher feature with the
   vendored OpenSSL provider, FTS5, plaintext-store read compatibility,
   temporary-store behavior, build time and binary size on native Linux, macOS
   and Windows runners. Record the decision and measurements. Change
   `deny.toml`, `NOTICE`, workspace dependencies or storage code only in later
   slices. Do not change storage behavior yet.
2. **Key contract and metadata.** Add the key type, encoding, generation,
   zeroizing and key identifier file checks with mock-store tests. Add the new
   audit action names. Keep storage plaintext and startup unwired.
3. **Encrypted storage open path.** Switch `rusqlite` to the chosen SQLCipher
   build and apply the approved `deny.toml` and `NOTICE` changes. Add the keyed
   open path, settings, `temp_store`, OS file lock and at-rest tests. Move
   existing storage tests to a test key. Do not wire startup or the CLI yet.
4. **Core startup wiring.** Inject `SecretStore` into startup, construct
   `OsSecretStore` in production, detect plaintext and artifact states, add
   fixed errors and audit events, keep safe mode unchanged.
5. **Explicit migration flow.** Add the core migration operation, copy,
   verification, recovery states and tests. Add the thin CLI wrapper, preview
   and confirmation. Update user docs and security controls.
6. **Later designs.** Key rotation, key backup or recovery, audit log
   encryption, encrypted exports and encrypted attachments each need their
   own design.

This design note starts none of these slices.
