# Encrypted Local Storage Slice 3 Implementation Plan

Status: Plan only. Revised on 2026-12-16 to close review gaps. Not approved.
Do not implement this slice until approved and all entry gates pass. The stop
conditions in the slice 1 spike report are still open. This plan does not
change dependencies, code, notices or storage behavior.

Date: 2026-12-15
Revised: 2026-12-16
Facts checked: 2026-12-17
Rust minimum reconciled: 2026-12-25

Design: `docs/superpowers/specs/2026-12-15-encrypted-local-storage-design.md`

Spike report:
`docs/superpowers/specs/2026-12-15-sqlcipher-build-spike-report.md`

Licence and notice packet:
`docs/superpowers/reviews/2026-12-15-slice-3-licence-notice-review/README.md`

## Entry gates

Slice 3 is the encrypted storage open path. Do not start it until all of these
are true:

- The design note amendment in Step 0 is approved. It records the two
  temporary slice 3 plaintext exceptions: the public legacy startup helper and
  the private test-only plaintext-reader compatibility helper.
- Maintainers and legal reviewers approve the licence and notice packet at
  `docs/superpowers/reviews/2026-12-15-slice-3-licence-notice-review/README.md`
  and record decisions D1-D3. This approves `BSD-3-Clause`, `blessing` and
  `WTFPL` for `sqlcipher-src`, or narrow scoped exceptions for that crate. It
  also records the SQLite `blessing` notice and the LibTomCrypt notice.
- Maintainers and legal reviewers approve the whole-binary third-party notice
  set and its placement (D4 and D5), including existing dependencies, not only
  the new packages. This covers the 273 release components in the refreshed
  packet and records the D4 decisions for the 102 lockfile-only packages and
  the Perl `Text-Template` build-helper file. The draft
  [D1-D5 decision note](../reviews/2026-12-16-slice-3-licence-notice-decisions.md)
  lists the trade-offs and recommendations. It leaves the decisions open.
- Maintainers record the explicit OpenSSL provider review. It confirms the
  vendored `openssl-src 300.6.1+3.6.3` build with OpenSSL 3.6.3, the `openssl`
  runtime provider, no system OpenSSL feature, no LibTomCrypt runtime provider,
  licence and notice terms, update rules and build tool requirements.
- Maintainers record the `cipher_memory_security` decision before slice 3
  starts and before Step 2: enabled, or disabled with a written reason. The
  decision must be linked from the provider review or the entry-gate record.
  The draft [decision note](../reviews/2026-12-16-cipher-memory-security-decision.md)
  describes the trade-offs and recommends OFF. It leaves the decision open.
- Native macOS and Windows spike runs pass and are recorded with run links.
- The slice 2 key contract is approved and merged. Slice 3 consumes that key
  wrapper and does not add a second key format.

Facts checked on 2026-12-17: the design note amendment was approved by the
Project Owner (@hyrated117) on 2026-12-15 and committed in `6fcd5d0`; the
checklist records it as the one closed gate. Slice 2 key contract commit
`4a2139f` is merged into `freebuff-base` by merge commit `528cd3a`, recorded in
the checklist. The checklist boxes for slice 2 and all other open gates stay
open, and this note approves no gate.

The [entry-gate closure checklist](../reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md)
lists the records and approvals still needed to close each open gate. It is a
draft and approves no gate.

If any gate is still open, stop. Do not skip or weaken a gate.

## Merge gates

Slice 3 must not merge until all of these are true:

- The design note amendment from Step 0 is merged and matches both temporary
  helpers and their allowed callers in the code.
- The Syft SPDX JSON check from Step 7 passes in CI and release. It scans a
  clean tree with no `target/` directory, includes SQLCipher and OpenSSL
  packages, and matches the lockfile versions.
- Native macOS and Windows storage tests and changed core startup tests pass,
  including the plaintext-reader compatibility tests and lock tests.
- The Rust 1.94.0 CI job passes.
- Fixed error, keyed creation and lock tests pass. Public errors and logs
  expose no raw SQLite text, raw OS error text, path, key or message content.
  Every fixed error returns `None` from `Error::source()`.
- The release dependency tree has no `aethermail-security` feature `test-keys`.
  The repository check over production Rust files finds no `expose_for_storage`
  caller outside the storage keyed open setup.
- The memory review is recorded, and the memory trade-off and zeroization
  limits are documented.
- The release packaging, signing and download-size review passes. The project
  `LICENSE`, updated `NOTICE`, third-party notice file and SBOM are attached
  and signed with the release assets.
- The final checks in Step 8 pass, including `cargo deny check` and the
  release build time and size review.

The Syft SBOM gap from the spike is a slice 3 merge gate, not an entry gate. Add
the check in Step 7, and do not block slice 3 entry on a check that does not
exist yet. If any merge gate is open, stop. Do not skip or weaken it.

## Goal

Switch the workspace to the approved bundled SQLCipher build. Add the keyed
storage open path in `storage`. Make key encoding, cipher settings, log control,
temporary storage, fixed errors and locking explicit and testable.

Keep core startup and the CLI on their current plaintext path in this slice.
Do not read the OS credential store from storage. The user-facing store stays
plaintext until slice 4 wires startup with a key.

## Scope

In scope:

- change the workspace `rusqlite` feature to
  `bundled-sqlcipher-vendored-openssl`;
- update `Cargo.lock`, the approved `deny.toml` allowlist and third-party
  notices for the whole release binary;
- remove the raw public error payloads and map all storage failures to fixed
  errors;
- add the keyed file open path, keyed creation for missing and empty files,
  cipher settings and raw BLOB key encoding;
- add the private test-only keyed in-memory path;
- disable SQLCipher internal logs on every storage connection;
- set `temp_store = MEMORY` on every storage connection;
- add the shared OS file lock for open storage sessions;
- add the single temporary unkeyed startup helper from Step 0;
- move existing storage tests to fixed test keys and add at-rest tests;
- add larger sort, FTS5 and memory-failure temporary-store tests with per-
  platform temporary-directory isolation;
- add plaintext-reader compatibility tests for no-write behavior, separate
  integrity checks and checkpoint behavior;
- add native macOS and Windows storage and core startup checks, a Rust 1.94.0
  check, and Syft SBOM verification tied to the release workflow;
- review SQLCipher memory options and key zeroization, and document the memory
  trade-off.

Out of scope:

- no `storage.key-id` file helper call, startup key lookup, `SecretStore`
  call or new audit action write from slice 4 or slice 5; the existing core
  audit events stay unchanged;
- no CLI command or user output change;
- no automatic or manual migration flow from slice 5;
- no key rotation, key backup, recovery phrase or key export;
- no new plaintext production open path, except the single temporary
  compatibility function in Step 0.

## Step 0: Confirm the approved design exception

The design note at
`docs/superpowers/specs/2026-12-15-encrypted-local-storage-design.md` now records
the approved slice 3 amendment under “Encryption boundary and storage
behavior”:

> Every production open path requires a key. Do not keep a public unkeyed file
> open helper. Outside the private migration reader and its tests, a plaintext
> open path is allowed only through the two temporary slice 3 exceptions below.
> Every other slice 3 open path requires a key.
>
> 1. **Temporary startup exception.** Until slice 4 wires startup to a key,
>    `storage` exposes one temporary public unkeyed file open function,
>    `Database::open_legacy_plaintext_for_startup`, for the single core startup
>    caller in `core/src/lib.rs`. It is deprecated, has no other caller, applies
>    the same path checks, shared `storage.lock`, log control,
>    `temp_store = MEMORY` and fixed error rules as the keyed path, and rejects
>    a non-empty file without SQLite magic text as unreadable without changing
>    it. It does not set a key and does not run cipher format checks. Slice 4
>    replaces the core call with the keyed open path and removes this function
>    and this exception.
>
> 2. **Temporary test-only exception.** Until slice 5 adds the private migration
>    reader, slice 3 unit tests in `storage/src/` may use one private
>    `#[cfg(test)]` plaintext-reader compatibility helper. It tests no-write
>    reads, separate integrity checks and checkpoints on a plaintext database
>    with no key. It is not public, has no production caller and must not be
>    used as the migration reader. Slice 5 replaces it with the private
>    migration reader and keeps the tests. This exception ends when the
>    migration reader is added.

The amendment is approved by the Project Owner and recorded in the design-note
change record dated 2026-12-15. Before Step 1, confirm the amended design note
is present and committed. It must be merged before slice 3 merges. If the
amendment is missing, changed or removed, stop. Do not wire startup early or add
either helper without the approved amendment.

Before Step 2, confirm the entry-gate `cipher_memory_security` decision is
recorded, with a written reason when disabled. If it is missing, stop. Step 2
must follow that decision.

The helper contracts are:

- Remove the public unkeyed `Database::open` and `Database::open_in_memory` from
  the storage API.
- Add exactly one public unkeyed file open,
  `Database::open_legacy_plaintext_for_startup`, for the current core startup
  caller only. It is not a general supported open path. It must stay public
  because core is a separate crate. Do not expose it as `Database::open`.
- Mark it deprecated with
  `#[deprecated(note = "temporary slice 3 startup compatibility; removed in slice 4")]`.
  Add `#[allow(deprecated)]` only at the single core startup call, with a short
  comment that names slice 4. Do not add a crate-level allow. The workspace
  must pass clippy with `-D warnings`.
- The keyed file path is the only supported public production open path. The
  keyed in-memory path is private and test-only. New code and tests use those
  paths, not the legacy helper.
- The private plaintext-reader compatibility helper is allowed only inside
  `#[cfg(test)]` unit tests in `storage/src/`. It is not a production open
  path, must not be public, and must not be the legacy startup helper. Slice 5
  replaces it with the private migration reader and keeps its tests.
- Do not add another public unkeyed open helper, caller or second plaintext
  test helper. Do not use the legacy helper in the CLI, the plaintext-reader
  tests or new library code. Dedicated tests for its contract call the same
  private implementation function inside `storage/src/`, not the deprecated
  public symbol, so the public helper keeps only the single core caller. Slice
  4 replaces the core call with the keyed open path and removes the helper and
  the startup exception.
- Add a repository check over Rust source files, not docs or plans, that only
  the core startup caller uses the legacy helper. The check must fail if the
  symbol appears in any `.rs` file outside its definition and that one
  annotated core call.
- Do not describe the user-visible store as encrypted yet.

## Step 1: Apply the approved dependency, licence, notice and provider gate

Do this step only after the entry gates pass.

1. Change the workspace `rusqlite` feature from `bundled` to
   `bundled-sqlcipher-vendored-openssl`.
2. Regenerate `Cargo.lock` without upgrading unrelated packages. Compare the
   seven added packages, their versions and licences with the approved slice 3
   licence and notice packet (`inventory/`), not only with the spike report. The
   packet records 273 release components and 102 lockfile-only packages. Stop
   if a package, version or licence is not in the approved packet or if an
   unrelated package changes.
3. Update `deny.toml` with the approved identifiers or scoped exceptions from
   D1. Do not add identifiers that legal review did not approve.
4. Review the whole release-binary notice set using the approved packet's
   273-component inventory, not only the new packages. Use `cargo metadata`
   and `cargo tree --locked -p aethermail-cli --edges normal --target <triple>`
   for the Linux, macOS and Windows x86_64 targets. `cargo tree` has no
   `--release` flag. `--edges normal` omits the bundled source build
   dependencies. Confirm `sqlcipher-src` and `openssl-src` with
   `cargo tree --locked -p aethermail-cli --edges normal,build -i sqlcipher-src --target <triple>`
   and
   `cargo tree --locked -p aethermail-cli --edges normal,build -i openssl-src --target <triple>`.
   Confirm all 273 release components and follow D4 for the 102 lockfile-only
   packages and the Perl `Text-Template` file. If a target build is not
   available, record that and review the complete normal dependency set for
   that target conservatively. Add every notice text that approved D4 requires
   to `THIRD_PARTY_NOTICES.md`. Record the review result and any target-specific
   gap.
5. Create the approved `THIRD_PARTY_NOTICES.md` file. Copy the exact licence
   files and paths in the approved packet inventory verbatim. Do not retype the
   texts. Use `openssl/LICENSE.txt` from the `openssl-src` crate. Include
   SQLCipher (`sqlcipher/LICENSE-sqlcipher`), `sqlcipher-src` (`LICENSE`),
   LibTomCrypt (`sqlcipher/LICENSE-libtomcrypt`) when D3 requires it, OpenSSL
   (`openssl/LICENSE.txt`), `openssl-src` (`LICENSE-MIT`, `LICENSE-APACHE`),
   `openssl-sys` (`LICENSE-MIT`), and every other component required by D4.
   Follow D4 for `openssl/external/perl/Text-Template-1.56/LICENSE` and the four
   lockfile-only packages (`rsqlite-vfs`, `sqlite-wasm-rs`, `thiserror` and
   `thiserror-impl`), including the recorded decision for the missing
   `rsqlite-vfs` licence file. Keep those packages in the packet and SBOM
   record even if D4 excludes them from the binary notice file.
6. Apply the recorded D2 and D3 decisions for SQLite `blessing` and LibTomCrypt.
   Include their approved notice wording or files when required. If legal
   decides a notice is not required, record that written decision in the notice
   review record. Do not leave the decision open or silently omit a file.
7. Confirm the approved OpenSSL provider review matches the build:
   `sqlcipher-src` still contains LibTomCrypt files, the build selects the
   `openssl` provider, the system-library feature is not used, and the pinned
   OpenSSL version and update rules are recorded. Stop if the provider choice
   changes.
8. Add the approved pointer in `NOTICE` and keep the existing AetherMail notice
   and trademark paragraph. Use the D5-approved pointer and link wording from
   the packet's `notice-drafts/`. Put the approved user links in `README.md`,
   `storage/README.md`, `docs/security/controls.md` and release notes. These
   links must not claim that the app store is encrypted before slice 4. Attach
   `THIRD_PARTY_NOTICES.md`, `LICENSE` and the updated `NOTICE` to release
   assets. Confirm these committed files are in tagged source archives and in
   any custom source archive. Confirm `THIRD_PARTY_NOTICES.md` is a real notice
   file, not a link-only stub, and contains every exact file required by
   approved D4 and D5 or links a file that ships in the same release bundle and
   source archive.
9. Run `cargo deny check`. It must report `advisories ok, bans ok, licenses ok,
   sources ok`. Stop on an unexpected failure or licence finding.

## Step 2: Add the keyed open path and raw BLOB key encoding

Before code, add `aethermail-security = { workspace = true }` and
`zeroize = { workspace = true }` to `[dependencies]` and
`aethermail-security = { workspace = true, features = ["test-keys"] }` to
`[dev-dependencies]` in `storage/Cargo.toml`. Do not enable `test-keys` in
normal dependencies, workspace default features, `core` or `cli`.

Add one production keyed file open path,
`Database::open_encrypted(path: impl AsRef<Path>, key: &DatabaseKey) -> Result<Self, StorageError>`
with the borrowed key from the merged slice 2 contract (do not add a second key
type). Add one private keyed in-memory helper for unit tests. Both use the
approved slice 2 key wrapper and the same setup code. Use
`DatabaseKey::expose_for_storage()` only during open setup and do not clone,
copy into a long-lived field or format the key.

The keyed in-memory helper must stay private and test-only:

- Put it behind `#[cfg(test)]` inside `storage/src/` as a `pub(crate)` helper,
  visible only to unit tests in the storage crate. Do not make it public and do
  not add a public feature flag for it.
- Integration tests in `storage/tests/` compile as a separate crate and cannot
  see `pub(crate)` items. Those tests use the public keyed file path with a
  temporary file and a fixed test key. Do not add a public `open_in_memory`
  helper just to reach them.

Add these slice 2 guardrails in this step:

- Add a repository check over production Rust source files (exclude tests and
  `#[cfg(test)]` code) that no crate except the storage keyed open setup calls
  `expose_for_storage`. The definition in `security/src/key.rs` is allowed.
- Add a check that the normal release tree has no `aethermail-security` feature
  `test-keys`, using
  `cargo tree --locked -p aethermail-cli --edges normal -e features`.
- Do not call `read_storage_key_id`, `create_storage_key_id`, `StorageKeyId`,
  `STORAGE_KEY_ID_FILE_NAME` or any `storage.key-id` helper from `storage`,
  `core` or `cli`. Do not write new key failure or migration audit actions.
  Those are metadata for slice 4 and slice 5. Keep the existing core audit
  events unchanged.

### Keyed file creation and open rules

`Database::open_encrypted(path: impl AsRef<Path>, key: &DatabaseKey)` must
define these cases before any schema migration or data write:

- Check the path layout in this order. First, check the parent directory
  separately with normal directory metadata: it must already exist and be a
  directory. Do not create it. Do not apply regular-file or Unix `0600` checks
  to it. A missing or non-directory parent returns fixed `IoFailed`. Next,
  check the `storage.lock` path and acquire the shared lock under Step 5 rules
  without blocking. Keep the lock held before checking or touching the
  database. Then, under the lock, check the database path, temporary path and
  each sidecar separately: reject a symbolic link or any non-regular file, and
  require or set mode `0600` on Unix for regular files only.
- Missing file: check that the final database path, temporary path and all
  sidecars and temporary sidecars are absent, then create a temporary database
  file in the same parent directory with create-new semantics and mode `0600`
  on Unix. Use the fixed sibling temporary name `<database-path>.open-tmp`, not
  the final path and not the slice 5 migration name
  `aethermail.sqlite.encrypt-tmp`. Check the temporary path and its sidecars
  with the same regular-file, symlink and permission rules. Do not overwrite any
  existing path. Do not use the old helper that creates the final database path
  directly. Run the shared setup rules below on the temporary database. After
  setup and schema migration, checkpoint and close the temporary connection,
  confirm its sidecars are gone, re-check that the final path and sidecars are
  still absent, and atomically rename the temporary database to the final path
  without replacing an existing file. Reopen the final path with the same key
  through the same keyed setup to verify it. The call owns only files it
  creates. If setup, migration, rename or verification fails, remove the
  temporary database and any final database or sidecars this call created;
  keep `storage.lock`.
- Existing zero-byte file: treat it as a new encrypted database only when no
  sidecar, temporary file or temporary sidecar exists. Otherwise return fixed
  `Unreadable` without changing files. Do not delete or rename the pre-existing
  empty file on failure. Set the key and pass the key check before schema
  migration or data write. A failure before any write leaves the zero-byte file
  unchanged. A failure after a write returns the fixed error and leaves the
  file for recovery; do not delete or overwrite it.
- Existing non-empty file: do not migrate or change WAL settings before the
  path checks and key check pass. Reject a plaintext SQLite file with the fixed
  `Unreadable` error and leave the database and all sidecars unchanged.
  Wrong-key, tampered, truncated, encrypted-but-unreadable or unsupported files
  also return `Unreadable` without changes.
- If a sidecar exists for a missing or zero-byte database, or a temporary
  sidecar or temporary database file exists for a missing database, return the
  fixed `Unreadable` error without changing the database, sidecars or temporary
  files.
- Confirm the call never creates or leaves a partial final database, temporary
  database or sidecar after a failed new creation. `storage.lock` may remain. A
  successful new database must contain no SQLite magic text and must reopen with
  the same key.

### Raw key encoding

The slice 2 key contains 32 raw key bytes. SQLCipher treats those 32 bytes as a
passphrase and runs PBKDF2 if they are passed directly to `Connection::key`.
That is not the approved format. Use the raw 256-bit key form instead.

- Encode the 32 bytes as lowercase hex. Build the 67-byte ASCII BLOB literal
  `x'<64 lowercase hex characters>'`.
- Keep the literal in a fixed `Zeroizing<[u8; 67]>` buffer that clears itself
  on drop, as approved in slice 2. Do not use a `String`, `Display` or `Debug`
  path that can expose the key.
- Pass the 67-byte literal to the safe
  `Connection::key(Some("main"), literal.as_slice(), false)` method from
  `rusqlite`'s `codec` feature. The database-name argument is `Option<N>` in
  rusqlite 0.44; `Connection::key("main", ...)` does not compile. `rekey` is
  always `false`.
- Never pass 32 raw bytes to `Connection::key` as a passphrase. Never build
  `PRAGMA key = ...` SQL in production code. Never log or format the key.
- Clear the literal buffer after the key call and on every error path.

Tests with fixed keys must check:

- a keyed database reopens with the same 32-byte key;
- passing the same 32 bytes directly to `Connection::key` does not open it;
- the BLOB literal and `PRAGMA key = \"x'<64 hex>'\"` open the same test database;
- a wrong key fails with the fixed error from Step 3;
- keyed open of an existing plaintext SQLite database fails with the fixed
  unreadable error and leaves the database and all sidecars unchanged, with no
  new sidecar or key file created and no migration or WAL change; record the
  bytes before and after. Test both rollback-journal and WAL-mode plaintext
  fixtures. The shared `storage.lock` may be created or reused under the Step 5
  rules, and it is the only allowed new file;
- keyed open of a missing file creates the encrypted database through a
  temporary sibling file and rename; it reopens with the same key, has no
  SQLite magic text, uses private permissions, and leaves no temporary file
  or temporary sidecars; after close, only the database and `storage.lock`
  remain;
- keyed open of a zero-byte file with no sidecars initializes an encrypted
  database; a missing or zero-byte database with any sidecar is rejected
  unchanged; a zero-byte file with a temporary file is rejected unchanged with
  fixed `Unreadable`;
- a missing-file creation does not overwrite a final path or temporary path
  that appears before rename; it returns a fixed error and leaves the other
  file unchanged;
- a failed new creation leaves no partial final database, temporary database or
  sidecar from that call; `storage.lock` may remain;
- the key-check query reads an encrypted schema page for an existing non-empty
  database, maps wrong-key and read failures to fixed `Unreadable`, and does
  not treat a zero-byte file as proof of a valid existing key;
- keys do not appear in errors, `Debug` output or captured stderr.

Use fixed test keys through the approved slice 2 key type and test constructor
or mock path. Do not add a second key format or a public raw-key test API.

### Cipher setup and checks

Apply the same order on every keyed connection:

1. Open the connection. Do not run migrations or write data yet.
2. Disable SQLCipher logs and read the setting back, as in Step 3.
3. Set `temp_store = MEMORY` and read it back, as in Step 4.
4. Set the raw BLOB key with
   `Connection::key(Some("main"), literal.as_slice(), false)`.
5. Set the approved cipher settings, including the recorded
   `cipher_memory_security` choice, and read them back.
6. Run `SELECT count(*) FROM sqlite_schema` as the key-check query before any
   migration or data write. For an existing non-empty file, it must read the
   encrypted schema page and succeed. For a new empty file (the temporary file
   for a missing database, or an existing zero-byte file with no sidecars),
   require the query to return `0` with no schema migration, WAL change or data
   write. Treat that result as key install, not as proof that an existing key is
   correct. The first write initializes page 1 with the installed key.
7. Map any wrong-key, cipher, format, first-read or key-check failure to fixed
   `Unreadable` from Step 3. A migration SQL failure after the key check uses
   the fixed `MigrationFailed { version }` mapping.
8. Run schema migrations and WAL setup only after the key check passes. Do not
   change WAL settings on an existing non-empty file before the key check.

Pin the SQLCipher format from the spike report: `kdf_iter=256000`, page size
4096, HMAC enabled, plaintext header size 0, HMAC-SHA512 and
PBKDF2-HMAC-SHA512. Tests assert these values, `cipher_version`
`4.21.0 community`, provider `openssl` and provider version
`OpenSSL 3.6.3 9 Jun 2026`. Stop if a pinned value changes.

Confirm the `cipher_memory_security` decision recorded for the entry gate
before Step 2. If enabled, add `PRAGMA cipher_memory_security = ON` after the
cipher settings and before the key-check query, read it back, and include it in
tests. If disabled, keep the written reason. Step 8 reviews against this same
recorded decision; do not change the setup order later.

## Step 3: Control SQLCipher logs and define fixed storage errors

SQLCipher 4.6 and later sends `ERROR` and `WARN` logs to stderr on Linux and
Windows, and to the device console on Apple platforms by default. The spike
wrong-key open printed three `ERROR CORE sqlcipher_...` lines. These lines must
not reach user terminals or test logs in production.

### Log control

- Run `PRAGMA cipher_log_level = NONE` as the first statement on every
  connection. Run it before the key is set and before any page is read, schema
  migration runs or query executes. Include keyed in-memory connections, the
  legacy startup helper, the private test-only plaintext-reader compatibility
  helper and the future migration reader.
- Read the pragma back. It must return `NONE`. If the pragma is missing or
  fails, return the fixed `Unreadable` error and do not continue.
- Do not use `PRAGMA cipher_log` to send logs to a file. Do not enable
  SQLCipher logging in production or tests that use production open code.
- Add a subprocess test. The child test performs a wrong-key open through the
  production path. The parent captures the child's stdout and stderr and checks
  that:
  - the result is the fixed error;
  - stderr has no `ERROR CORE`, `sqlcipher_` or SQLCipher log line;
  - output has no key hex, key identifier, marker string or path;
  - the fixed error text and `Debug` output have no raw SQLite text.
- Split the private setup helper so a unit test inside `storage` can inspect
  the connection after the log, temp-store and cipher steps and before the
  key-check query runs. Confirm `cipher_log_level` is `NONE` there. Do not add
  a public test hook.

### Fixed error rules

The current `StorageError` exposes raw `rusqlite::Error` and `std::io::Error`
values through `Display`, `Debug` and `source()`. Some messages include paths
and SQLite text. Replace this public error surface in this slice.

- Do not expose raw `rusqlite::Error`, raw `std::io::Error`, OS error text,
  SQLite error text, a file path, key material, key identifier, search terms or
  message content through `Display`, `Debug` or `Error::source()`.
- Map every SQLite and OS error at the storage boundary, including queries,
  migrations, schema reads, path and sidecar checks, lock setup, checkpoint
  results and temporary-store failures. Do not rely on `?` to leak a raw
  error.
- Remove the public blanket `From<std::io::Error>` and
  `From<rusqlite::Error>` conversions for `StorageError`, or make them map to
  fixed variants without context. Do not keep a blanket `?` path that can
  bypass the required mapping.
- Use fixed variants with fixed text. The final names can follow project style,
  but the mapping must be:
  - wrong key, tampered ciphertext, unsupported cipher or format, missing or
    failed `cipher_log_level` or other cipher pragma, first-read failure, keyed
    open of a plaintext file, plaintext integrity failure, or non-busy
    checkpoint failure -> fixed `Unreadable` error, such as "storage is
    unreadable";
  - shared open blocked by an exclusive lock, exclusive lock attempt blocked
    by another holder, SQLite busy error, or checkpoint result row with a
    nonzero busy flag -> fixed `InUse` error, "storage is in use";
  - symbolic link, non-regular database, sidecar or lock file, or a rejected
    tampered sidecar -> fixed `InvalidPath` error, with no path in the text;
  - missing or failed `temp_store` pragma or readback, temporary-store
    allocation failure, or any `SQLITE_NOMEM` during setup or an operation ->
    fixed `TempStoreFailed` error, with no raw SQLite text;
  - OS file, path, permission, lock setup, rename or cleanup failure ->
    fixed `IoFailed` error, with no raw OS text;
  - other SQLite statement, query or schema-read failure -> fixed
    `OperationFailed` error, with no raw SQLite text;
  - migration failure -> fixed `MigrationFailed { version }` error, with only
    the numeric version;
  - schema newer than supported -> `SchemaTooNew { found, supported }`, with
    only the two numeric versions.
- `Debug` and `Display` must show only fixed text and allowed numbers. Do not
  derive `Debug` over raw payloads. `Error::source()` must return `None` rather
  than expose raw platform or SQLite errors. If diagnostic detail is needed
  for development, do not put it in public errors or logs.
- Core `StartupError::Storage` and `StorageAccessError::Storage` wrap this
  error. Confirm their output adds no path, key, content or raw error text.
- Update existing tests that match `StorageError::Io` or raw SQLite errors to
  match the fixed variants. Add tests that print `Debug` and `Display` for every
  fixed error, assert `Error::source()` returns `None` for every fixed error,
  and check that no raw SQLite text, OS text, path, key or marker string
  appears.

## Step 4: Add temporary-store tests with per-platform directory isolation

The spike found compile option `TEMP_STORE=2`, but runtime `PRAGMA temp_store`
started at `0`. The compile option alone is not enough. The default can still
change with compile flags or libraries.

- Set `PRAGMA temp_store = MEMORY` on every connection before key setup, as
  listed in Step 2 and Step 5, and in the private test-only plaintext-reader
  compatibility helper from Step 6. Read it back and require `2`.
- Map `SQLITE_NOMEM` and temporary-store allocation or memory failures to
  `TempStoreFailed` from Step 3. Never retry with file temporary storage.
  Include no raw SQLite text in the error.
- Add larger tests that use a deterministic workload with many messages and
  long bodies. Include an unindexed `ORDER BY` sort and FTS5 search or index
  merge. Use a small `cache_size` in the test only to make a spill more likely.
  Inject it through a private `#[cfg(test)]` setup hook. Do not add a public
  cache-size option.
- Isolate the temporary directory correctly on each platform:
  - On Unix and macOS, set `SQLITE_TMPDIR` and `TMPDIR` to the isolated child
    directory in the child environment.
  - On Windows, SQLite does not use `SQLITE_TMPDIR`. Set both `TMP` and `TEMP`
    to the isolated child directory in the child environment, because SQLite
    uses the Windows temporary path and checks `TMP` and `TEMP`. Do not rely on
    `SQLITE_TMPDIR` on Windows.
  - Set these variables only through the child process environment. Do not call
    unsafe environment setters in a multithreaded test process.
- First run a test control with `temp_store = FILE` in an isolated child process
  with the platform-specific isolated directory from above. Use a private
  test-only connection for this control; production open code must always set
  `temp_store = MEMORY`. The workload must create a temporary file in that
  directory. If it does not, increase the workload until it does. This proves
  the test can observe a spill and that the isolation works on that platform.
  If no workload can prove it, stop and record the gap.
- Run the same workload through the production keyed path with
  `temp_store = MEMORY` in a child process with an empty isolated directory.
  Check that the directory stays empty during and after the workload. Check
  that after close the data directory contains only the encrypted database
  file and the persistent `storage.lock`, with no plaintext temporary file,
  sidecar or key file.
- Force an in-memory temporary allocation failure in an isolated child process.
  Prefer SQLite's `hard_heap_limit` setting if the pinned build supports it, so
  the check works on Linux, macOS and Windows. Set it after open and setup,
  record the value, and let the child exit after the check. Otherwise use a
  monitored platform memory limit. Check that the operation returns
  `TempStoreFailed`, creates no temporary file, does not fall back to file
  storage or plaintext, and leaves the database readable in a fresh process.
  If a platform cannot force the allocation failure, record the gap and stop.
  Do not claim that the memory-failure path is tested.
- Assert compile options `TEMP_STORE=2` and `HAS_CODEC`. Stop if a compile
  option differs.

## Step 5: Add the shared file lock and the temporary startup helper

### Shared `storage.lock` rules

- Use the OS shared lock on `storage.lock` in the same directory as the
  database. Use the standard-library file locking API, so no new crate is
  needed.
- Before creating, opening or locking `storage.lock`, check its parent directory
  separately as in Step 2. It must already exist and be a directory. Do not
  create it or apply regular-file or Unix `0600` checks to it. A missing or
  non-directory parent maps to fixed `IoFailed`.
- Reuse an existing `storage.lock`. On Unix, validate it and keep it at mode
  `0600`. If it is missing, create it with create-new semantics and mode
  `0600`. If it already exists, open it read-write without truncation. Do not
  delete or recreate the lock file. Do not delete it on drop. Only test
  temporary directories may remove it.
- Reject a symbolic link or any non-regular file at the lock path with the
  fixed error from Step 3. Apply the same regular-file and symlink checks to
  the database and sidecars before opening.
- Acquire the shared lock without blocking before checking, opening or creating
  the database. Hold the lock file handle while `Database` is open. Release it
  on drop or process exit. Do not use a PID file.
- Keep the drop order explicit: store the SQLite connection before the lock
  handle in `Database` (Rust drops fields in declaration order), or implement
  equal cleanup. Close the connection before releasing the shared lock. Never
  release the lock while the connection is open.
- Two shared holders can coexist. If an exclusive holder has the lock, a shared
  open must return the fixed `InUse` error, "storage is in use", close its lock
  handle and make no database or sidecar change. The same fixed error applies
  when an exclusive lock test attempt is blocked by a shared holder. Add a
  private `#[cfg(test)]` lock helper for that exclusive attempt so the test
  checks the fixed `InUse` mapping without adding a public migration API.
- Add lock tests:
  - two shared opens coexist;
  - an exclusive lock attempt fails while a shared lock is held;
  - a shared open fails with the fixed `InUse` error while an exclusive lock is
    held, and does not create or modify the database;
  - dropping a `Database` releases the shared lock;
  - a dead child process does not leave a blocking lock;
  - an existing valid `storage.lock` is reused, its marker bytes are not
    truncated, and its Unix mode is set to `0600`;
  - a symlinked or non-regular `storage.lock` is rejected with the fixed error.
    On Unix, test a symlink. On Windows, test a directory at the lock path as
    the non-regular case. Add a Windows symlink test only when the runner can
    create symlinks; otherwise record the platform limit. Do not skip both.
- Note that `storage.lock` remains in the data directory after a normal close.
  Update tests and docs that expected only the database file to remain.

### Temporary startup helper setup

`Database::open_legacy_plaintext_for_startup(path)` must behave as follows:

- Remove the public `Database::open` and `Database::open_in_memory` methods.
  `open_legacy_plaintext_for_startup` replaces `Database::open` for the single
  core startup call. Update that call in `core/src/lib.rs` with
  `#[allow(deprecated)]` and a short comment naming slice 4. Do not add a
  crate-level allow. Move storage unit-test calls from `open_in_memory` to the
  private keyed in-memory helper from Step 2 so the tree builds; complete the
  remaining test migration in Step 6.
- Take the shared `storage.lock` and hold it for the lifetime of `Database`.
- Run the same separate parent-directory check and file and sidecar path
  checks, regular-file checks, symlink rejection and Unix `0600` permissions as
  the keyed path.
- Before opening an existing non-empty file, read its first 16 bytes. If they
  are not the SQLite magic text `SQLite format 3\0`, return the fixed
  `Unreadable` error without opening or changing the file. This keeps the
  helper from touching an encrypted store. Treat a missing file or an existing
  zero-byte file with no sidecars as a new plaintext database. If a sidecar
  exists for a missing or zero-byte database, return fixed `Unreadable` without
  changing files.
- Set `cipher_log_level = NONE` and `temp_store = MEMORY`, and read both back,
  with the same order and fixed errors as the keyed path. Do not set a key and
  do not run key derivation or cipher format checks.
- Apply the current busy timeout (5 seconds, `Duration::from_secs(5)` in
  `storage/src/database.rs`), schema migrations, WAL journal mode,
  `synchronous = NORMAL` and sidecar checks. The current open path sets these
  after `migrate()` and finishes with `restrict_sidecars()`. These preserve
  current core startup behavior.
- Map every failure to a fixed error from Step 3. Do not run migrations, WAL
  setup or a write before the path, header, lock, log and temp-store checks
  pass.
- It is used only by the single annotated core startup call. Do not use it in
  tests, including plaintext-reader tests, and do not use it in the CLI or new
  library code.

Add explicit tests for the legacy helper. These tests call the private
implementation function that `open_legacy_plaintext_for_startup` delegates to
inside `storage/src/`, not the deprecated public symbol. That keeps the public
helper to the single core caller and avoids a test-only `#[allow(deprecated)]`.

- A non-empty encrypted SQLCipher file and a non-empty file with arbitrary
  non-SQLite bytes are rejected with fixed `Unreadable`; their bytes and
  sidecars stay unchanged.
- A `-wal`, `-shm` or `-journal` sidecar on a missing or zero-byte database is
  rejected with fixed `Unreadable` without changing the database, sidecars or
  temporary files. Only the allowed `storage.lock` creation or reuse may occur.
- After setup, read back `cipher_log_level = NONE` and `temp_store = MEMORY`
  (value `2`) through a private `#[cfg(test)]` inspect hook. Do not add a public
  test hook.
- A failure before write on a missing file leaves no database or sidecar. A
  pre-existing zero-byte file stays zero bytes when setup fails before write.

Add the repository check for the helper now. It must scan Rust source files
only, not docs or plans, and fail if the symbol appears outside its definition
and the one annotated call in `core/src/lib.rs`. Check that clippy with
`-D warnings` accepts the single `#[allow(deprecated)]` call site.

Update core startup tests for the persistent lock file. Keep the checks that
safe mode does not create the database or lock file, and that standard startup
still opens a plaintext database. Run these core tests in the native macOS and
Windows jobs in Step 7.

## Step 6: Move tests to keys and add at-rest and plaintext-reader tests

### Keyed test migration and at-rest checks

- Move existing in-memory storage tests that need the private keyed in-memory
  helper into `storage/src/` unit tests. Keep public integration tests in
  `storage/tests/storage.rs` and change them to use the public keyed file path
  with a temporary data directory and fixed test key. Do not expose a public
  test-only helper or feature.
- Move existing file storage tests to the keyed path with fixed test keys.
- Migrate raw test fixtures and inspections. Tests such as
  `newer_schema_file_is_not_modified` and
  `read_only_newer_schema_returns_schema_too_new` must create encrypted
  fixtures through a keyed test setup path or a raw connection with the test
  key. Replace unkeyed `rusqlite::Connection::open` inspections with raw byte
  checks or keyed test connections. Update empty-file, sidecar-permission,
  rejected-insert and permissions tests to use encrypted fixtures and expect
  the persistent `storage.lock`.
- Do not add new production plaintext test paths. The only test-only plaintext
  path is the private plaintext-reader compatibility helper allowed by Step 0.
  Dedicated legacy-helper tests exercise the private implementation used by the
  temporary startup exception.
- Add at-rest tests. Use marker strings in every message field. Check the raw
  database, WAL, shared-memory and journal files for markers and SQLite magic
  text after insert, update, delete, search and checkpoint. Check again after
  close. Check `storage.lock` for markers and confirm it holds no message data.
  Check private file permissions and sidecar checks still work. After close,
  only the encrypted database and the persistent `storage.lock` may remain.
- Run all existing storage tests through the keyed path. Do not hide failures.
- Keep the plaintext-open rejection test from Step 2: keyed open must fail
  without changing an existing plaintext database.

### Plaintext-reader compatibility tests

The spike report requires slice 3 to test explicit no-write behavior, integrity
checks and checkpoint behavior for a plaintext database read with the SQLCipher
build and no key. The migration reader is not implemented until slice 5. Add
these tests now with the private test-only helper allowed by the Step 0 design
amendment, inside `storage/src/` unit tests. The helper must not be public, must
not be the legacy startup helper and must not be used by production code. Slice
5 replaces it with the private migration reader and keeps these tests.

The helper must run `PRAGMA cipher_log_level = NONE` and
`PRAGMA temp_store = MEMORY` first and read both back, in the same order and
with the same fixed errors as the keyed path, before any read, integrity check
or checkpoint. It must not set a key or run cipher format checks. Add tests that
assert the `NONE` and `2` readbacks.

Use a fixture with schema version 1, several messages and an FTS5 index. Add
tests for:

- **No-write read:** use a rollback-journal fixture and a read-only plaintext
  connection with no key through the private test helper. Read the schema
  version, read rows and search FTS5 only. Do not run SQLite `PRAGMA
  integrity_check` or the FTS5 integrity command on this connection. Require
  the schema version to stay unchanged and the schema objects, rows and files
  to stay unchanged. Record the database bytes before and after and require no
  change. Require no migration, no WAL or journal mode change, and no new
  database, sidecar, key or lock files from this helper.
- **Integrity checks:** keep this separate from the no-write test. Run SQLite
  `PRAGMA integrity_check` and the FTS5 external-content integrity command
  with rank 1 through the plaintext helper. FTS5 `integrity-check` uses a
  special `INSERT` command, and validation can reject a read-only connection or
  merge index segments and write. Record the observed behavior on the pinned
  build. Run a check that needs write access on a disposable copy, never on the
  intact source fixture, and do not call it no-write. A valid fixture passes
  both checks. A corrupted fixture fails with the fixed `Unreadable` error,
  with no repair, overwrite or automatic delete. Record source-fixture bytes
  before and after and require no change.
- **Checkpoint success:** build a WAL-mode fixture with committed rows present
  in the WAL and automatic checkpointing disabled. Run
  `PRAGMA wal_checkpoint(TRUNCATE)` through the plaintext test helper. Read the
  returned `(busy, log, checkpointed)` row and require a zero busy value.
  Require success, WAL truncation or removal, unchanged schema and data, and
  rows and FTS5 matches still readable after close and reopen.
- **Checkpoint busy or failure:** hold a read transaction on a separate
  plaintext connection that blocks the checkpoint. Use a zero busy timeout on
  the checkpoint connection. Run `PRAGMA wal_checkpoint(TRUNCATE)` through the
  helper. Inspect both the SQLite result and the returned
  `(busy, log, checkpointed)` row. A nonzero busy value or SQLite busy error
  must return the fixed `InUse` error. Require no WAL truncation, no swap or
  migration copy, and unchanged schema and rows. A non-busy checkpoint failure
  maps to the fixed `Unreadable` error and also stops without migration
  changes. Test both a returned busy row and an SQLite busy error if the build
  can produce both. Add a test for a non-busy checkpoint failure and require
  fixed `Unreadable` without WAL truncation or migration changes.

Run these tests on Linux, macOS and Windows with the native test jobs in
Step 7.

## Step 7: Add native platform checks, Syft checks and release checks

### Native and Rust 1.94.0 checks

Historical workflow facts checked on 2026-12-17 (before the Rust minimum
update):

- `.github/workflows/ci.yml` has four jobs, all on `ubuntu-latest`: `rust`
  (fmt, clippy, test, release build), `cross-platform` (`cargo check -p
  aethermail-security` for `x86_64-apple-darwin` and `x86_64-pc-windows-msvc`),
  `supply-chain` (`cargo-deny-action` with `rust-version: "1.89.0"`) and
  `audit` (pinned RustSec `audit-check` v2.0.0 running `cargo audit` with
  `checks: write`).
- `ci.yml` has no native macOS or Windows test job and no explicit Rust 1.89.0
  test job. `.github/workflows/release.yml` also runs on `ubuntu-latest` only.
- `Cargo.toml` sets `rust-version = "1.89"`; `rust-toolchain.toml` sets
  `channel = "stable"` with `clippy` and `rustfmt`.
- CI and release pin
  `actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1` (v7.0.1) and
  `actions-rust-lang/setup-rust-toolchain@a188e68d0fd2bd36ad51dccb2b07ba6e75105f30`
  (v2.0.1).

Rust minimum update (2026-12-25): the current workspace minimum is Rust
1.94.0. `sqlx 0.9.0` and `0.9.1` require Rust 1.94.0, and the workspace tests
pass on Rust 1.94.0. Do not pin `sqlx 0.8.6` to keep Rust 1.89.0: it requires
`libsqlite3-sys ^0.30.1`, which conflicts with `rusqlite 0.43`'s
`libsqlite3-sys ^0.40.0`. Downgrading `rusqlite` to match would replace the
pinned SQLCipher build that uses `sqlcipher-src 420.0.0` with bundled SQLCipher
4.5.7 in `libsqlite3-sys 0.30.1`, which would break the pinned cipher build and
SBOM records. This update changes no gate status.

- Add native macOS and Windows CI jobs for the storage tests and the changed
  core startup tests, including the plaintext-reader compatibility tests and
  lock tests. Run at least `cargo test -p aethermail-storage --locked` and
  `cargo test -p aethermail-core --locked`. Use native runners with the x86_64
  architecture from the spike matrix, or record the actual runner OS and
  architecture in the log if the runner label changes. On Windows, cover the
  non-regular `storage.lock` case with a directory and add a symlink test only
  when the runner can create symlinks; record the limit if it cannot. Keep the
  existing security crate cross-target checks. A Linux cross-target `cargo
  check` is not a substitute.
- Add a Linux CI job with Rust 1.94.0 that runs the storage tests and workspace
  tests. Rust 1.94.0 is the workspace minimum version.
- Add a release-tree check that
  `cargo tree --locked -p aethermail-cli --edges normal -e features` contains no
  `aethermail-security` feature `test-keys`. Fail if it appears.
- Review CI and release timeouts and caching for the longer vendored OpenSSL
  build. Record the first-run time and the cached-run time.

### Syft SPDX check in CI and release

Current workflow facts checked on 2026-12-17: `.github/workflows/release.yml`
runs `anchore/sbom-action@dfcb83b97731532d72be422cbc51ee64adb6fd56` (v0.24.4)
with `path: .`, `format: spdx-json`,
`output-file: dist/aethermail-linux-x86_64.spdx.json`, `upload-artifact: false`,
`upload-release-assets: false`, and no `syft-version` input or `target/` guard.
It runs this step before tests and build, with caching disabled on the setup
step. CI has no SBOM job or SPDX validation step.

- Use the same pinned `anchore/sbom-action` revision in CI and release. Set an
  explicit `syft-version` input to the action revision's pinned default (Syft
  v1.57.2 for action v0.24.4), or update both workflows and this plan if a
  different pinned version is chosen. Record it. Do not rely on an unpinned
  Syft version.
- Keep the SBOM generation step before the build and scan the repository root
  with `path: .`. This lets Syft's Rust lockfile cataloger read `Cargo.lock`
  while avoiding build output. Do not scan only the built binary or `target/`;
  a binary-only scan is not reliable for the bundled C libraries and can miss
  or misreport the lockfile packages.
- Require a clean tree with no `target/` directory during the scan. In CI, run
  SBOM generation in a dedicated job or before any toolchain cache restore,
  with Cargo cache disabled for that job. In release, keep caching disabled. Add
  a step that fails if `target/` exists immediately before Syft runs. Do not
  rely on step order alone.
- Create `dist/` and generate `dist/aethermail-linux-x86_64.spdx.json` in SPDX
  JSON format in both CI and release, after checkout and before test or build
  steps. In release, keep it in `dist/` so it stays in checksums, signing and
  the GitHub release.
- Add a checked-in validation script using the CI runner's standard tools. It
  must read `Cargo.lock` and the SPDX JSON and fail if:
  - the SPDX file is missing, empty or not valid JSON;
  - the `sqlcipher-src` package is missing;
  - the `openssl-src` package is missing;
  - either package has a missing or duplicate entry;
  - the SPDX `versionInfo` for `sqlcipher-src` or `openssl-src` does not equal
    the exact version in `Cargo.lock`.
  These crate packages are the Syft representation of SQLCipher and OpenSSL.
  If Syft reports different names, update the script and this plan with the
  observed output and keep the exact lockfile version check. Do not weaken the
  check to a text search or accept a missing component.
- Run the validation script immediately after SBOM generation, before test or
  build steps, in both CI and the release workflow as a slice 3 merge gate. A
  failure must stop the job. A missing SQLCipher or OpenSSL package, a version
  mismatch or a target directory present during the scan is a merge stop
  condition.

### Release packaging, signing and download-size checks

Current workflow facts checked on 2026-12-17: `.github/workflows/release.yml`
copies only the release binary into `dist/`, creates `SHA256SUMS` over
`aethermail-linux-x86_64` and `aethermail-linux-x86_64.spdx.json`, signs those
files and `dist/SHA256SUMS` with cosign, and uploads `dist/*`. It does not copy
`LICENSE`, `NOTICE` or `THIRD_PARTY_NOTICES.md`, and has no download-size check.

- Copy `LICENSE`, `NOTICE` and `THIRD_PARTY_NOTICES.md` into `dist/` in the
  release workflow. Include them in `SHA256SUMS`, the cosign signing loop and
  the uploaded release assets. Confirm tagged source archives include the
  committed files and include `LICENSE`, `NOTICE` and
  `THIRD_PARTY_NOTICES.md` in any custom source archive.
- Verify the release asset list includes the binary, SPDX SBOM, project
  `LICENSE`, updated `NOTICE`, third-party notice file, checksum file and
  Sigstore bundles. Verify checksums and verify the cosign signatures for every
  signed file, including the notices and SBOM.
- Measure the Linux release binary size and the compressed download/archive
  size. Compare with the spike report: 9,479,768 bytes (9.04 MiB) for the raw
  binary. Also check the user download size with the notice and SBOM attached.
  Stop if maintainers reject the new download size or packaging. Record the
  measurements.
- Rebuild the Linux release binary in a fresh target directory and record wall
  time and binary size. Compare with the spike report. Stop if maintainers
  reject the new time or size.

## Step 8: Review memory behavior, update docs and run final checks

### Memory and key zeroization review

- Review every key copy on the storage path: the slice 2 credential text, the
  slice 2 key wrapper, the 67-byte BLOB literal buffer, the call to
  `Connection::key` and SQLCipher internal key state. Confirm the slice 3 code
  adds no `String`, `Debug`, `Display` or logging copy of the key. Confirm the
  literal buffer clears on success, error and drop.
- Confirm the `cipher_memory_security` entry-gate decision matches the pinned
  4.21.0 build and Step 2. If enabled, confirm the Step 2 setup order, readback
  and tests include it, and measure the impact. If disabled, confirm the reason
  is recorded. Do not claim full memory zeroization or protection from a
  compromised user session, swap, hibernation or core dumps.
- Record the review result in the change record. Add a test or review check
  that no key appears in errors, debug output, logs or related docs. Do not use
  unsafe memory inspection.

### Documentation updates

- Update `storage/README.md` and the Rust doc comments in `storage/src/lib.rs`
  and `storage/src/database.rs`. State that the keyed open path exists, that
  the temporary public unkeyed startup compatibility function is removed in
  slice 4, that the CLI is not wired to a key yet, and that the app store
  remains plaintext until slice 4. Document `storage.lock`,
  `temp_store = MEMORY`, key buffer clearing and the memory limitation.
- Update `docs/security/controls.md` with the implemented storage temporary-
  store and lock behavior, and state the memory trade-off. Large sorts,
  listings and FTS5 searches use more memory and can fail with a fixed error
  instead of writing temporary files. Do not call the user-visible store
  encrypted. Keep the `Encrypted storage` row as not implemented in the app
  until slice 4.
- Update `docs/architecture/overview.md` so it no longer says the storage layer
  has no encryption. State that `storage` has a keyed open path, while the app
  still opens the plaintext startup path until slice 4.
- Update `CHANGELOG.md` for the SQLCipher build, keyed storage open path, fixed
  errors, lock, temporary-store behavior and third-party notices. Keep the
  statement that the app store is unencrypted until slice 4.
- Add the approved notice links from Step 1 to `README.md`,
  `storage/README.md`, `docs/security/controls.md` and release notes. These
  edits must not say the app store is encrypted.
- Do not change `README.md`, `ROADMAP.md` or `docs/security/controls.md` to say
  the store is encrypted until startup and CLI wiring pass in slice 4.
- Keep the description of key limits: the key is not recoverable if the OS
  credential entry is lost, and encryption does not protect a running session
  from compromise.

### Final checks

- Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets
  --locked -- -D warnings`, `cargo test --workspace --all-targets --locked` and
  `cargo deny check`.
- Run the storage and changed core startup tests on native Linux, macOS and
  Windows. Run the Rust 1.94.0 job. Run the Syft check from a tree with no
  `target/` directory and run the validation script.
- Run the repository check that only the core startup caller uses
  `open_legacy_plaintext_for_startup`. Review that the plaintext-reader helper
  stays private and `#[cfg(test)]` inside `storage/src/`.
- Run the repository check over production Rust files that only the storage
  keyed open setup calls `expose_for_storage`. Confirm the release tree has no
  `test-keys` feature.
- Confirm no `storage.key-id` helper is called and no new key failure or
  migration audit action is written in slice 3.
- Check that no key, raw SQLite error text, OS error text, path or message
  content appears in errors, logs, test output or audit details.
- Check that docs do not claim the app store is encrypted before slice 4 and
  that the `LICENSE`, `NOTICE` and `THIRD_PARTY_NOTICES.md` links resolve.
- Confirm `THIRD_PARTY_NOTICES.md` contains every exact notice text required by
  approved D4 and D5, or links a file that ships in the same release bundle and
  source archive. Confirm it is not a link-only stub and `NOTICE` keeps the
  project notice and trademark paragraph.

## Stop conditions

Stop and do not merge if any of these occurs:

- the design note amendment is missing, rejected or does not cover both
  temporary helpers and their allowed callers;
- licence, notice, OpenSSL provider or legal approval is missing, or the
  whole-binary notice review is incomplete;
- the `cipher_memory_security` decision is missing or not followed by Step 2;
- a new package or licence appears outside the approved set;
- native macOS or Windows storage or changed core startup tests fail or do not
  run, or the Windows non-regular lock case is not tested;
- the Rust 1.94.0 check fails;
- the Syft SBOM check fails, is missing in CI or release, runs with `target/`
  present, omits SQLCipher or OpenSSL, or does not match the lockfile versions;
- plaintext-reader tests fail, no-write tests are mixed with integrity checks,
  an integrity check changes the source fixture, or the reader changes schema,
  data or migrations instead of only checking or checkpointing as specified;
- another caller uses `open_legacy_plaintext_for_startup`, or another public
  unkeyed open helper is added, or the deprecated call allow appears outside
  the single core call;
- `test-keys` appears in the release tree, a production caller outside the
  storage keyed open setup calls `expose_for_storage`, or slice 3 calls a
  `storage.key-id` helper or writes a new key failure or migration audit action;
- the raw BLOB key test fails, or 32-byte passphrase keys still open the file;
- keyed open creates a missing database at the final path directly instead of
  through a temporary file and rename, overwrites an existing path or
  temporary path, leaves partial files from a new missing-file creation,
  accepts sidecars on a missing or zero-byte database, or removes a
  pre-existing zero-byte file on failure;
- keyed open changes an existing plaintext database or creates extra files;
- the key-check query does not read an encrypted schema page for an existing
  non-empty database, or a new empty file is treated as proof of a valid
  existing key;
- a wrong-key open prints SQLCipher stderr lines, or any public error, debug
  output or log leaks raw SQLite text, raw OS text, path, key or message
  content, or `Error::source()` returns a source for a fixed error;
- `temp_store = MEMORY` cannot be set, a plaintext temporary file appears, the
  per-platform temporary-directory control test cannot create a file, or
  memory failure falls back to file storage;
- `storage.lock` is deleted, recreated, truncated or left unlocked while a
  database is open, or lock contention or a busy checkpoint does not return
  the fixed `InUse`;
- the memory review is missing, or docs claim encryption or memory protection
  that does not exist, or docs still omit the keyed path or contradiction
  updates required in Step 8;
- release packaging, signing or download-size review is rejected;
- release build time or binary size is rejected by maintainers.
