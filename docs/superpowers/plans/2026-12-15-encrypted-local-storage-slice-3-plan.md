# Encrypted Local Storage Slice 3 Implementation Plan

Status: Plan only. Do not implement this slice until approved. The stop
conditions in the slice 1 spike report are still open. This plan does not
change dependencies, code, notices or storage behavior.

Date: 2026-12-15

Design: `docs/superpowers/specs/2026-12-15-encrypted-local-storage-design.md`

Spike report:
`docs/superpowers/specs/2026-12-15-sqlcipher-build-spike-report.md`

## Entry gates

Slice 3 is the encrypted storage open path. Do not start it until all of these
are true:

- Maintainers and legal reviewers approve `BSD-3-Clause`, `blessing` and
  `WTFPL` for `sqlcipher-src`, or approve a narrow scoped exception for that
  crate.
- Maintainers and legal reviewers approve the full third-party notice text and
  its placement.
- Native macOS and Windows spike runs pass and are recorded with run links.
- The slice 2 key contract is approved and merged. Slice 3 consumes that key
  wrapper and does not add a second key format.

If any gate is still open, stop. Do not skip or weaken a gate.

## Merge gates

Slice 3 must not merge until all of these are true:

- The Syft SPDX JSON check from Step 6 passes in CI and release. The SBOM must
  include SQLCipher and OpenSSL and its version fields must match the lockfile.
- Native macOS and Windows storage tests pass.
- The final checks in Step 7 pass, including `cargo deny check` and the release
  build time and size review.

The Syft SBOM gap from the spike is a slice 3 merge gate, not an entry gate. Add
the check in Step 6, and do not block slice 3 entry on a check that does not
exist yet. If any merge gate is open, stop. Do not skip or weaken it.

## Goal

Switch the workspace to the approved bundled SQLCipher build. Add the keyed
storage open path in `storage`. Make key encoding, cipher settings, log control,
temporary storage and errors explicit and testable.

Keep core startup and the CLI on their current plaintext path in this slice.
Do not read the OS credential store from storage. The user-facing store stays
plaintext until slice 4 wires startup with a key.

## Scope

In scope:

- change the workspace `rusqlite` feature to
  `bundled-sqlcipher-vendored-openssl`;
- update `Cargo.lock`, the approved `deny.toml` allowlist and third-party
  notices;
- add the keyed file open path, cipher settings and raw BLOB key encoding;
- disable SQLCipher internal logs on every storage connection;
- set `temp_store = MEMORY` on every storage connection;
- map key, cipher, format and open failures to fixed storage errors;
- add the shared OS file lock for open storage sessions;
- move existing storage tests to a fixed test key and add at-rest tests;
- add larger sort, FTS5 and memory-failure temporary-store tests;
- add native macOS and Windows storage checks, and Syft SBOM verification.

Out of scope:

- no startup key lookup, `SecretStore` call or audit flow change from slice 4;
- no CLI command or user output change;
- no automatic or manual migration flow from slice 5;
- no key rotation, key backup, recovery phrase or key export;
- no new plaintext open path, except the single temporary compatibility
  function in the decision below.

## Plaintext open rule decision

The design note says: "Every production open path requires a key. Do not keep a
public unkeyed file open helper. A plaintext open path exists only inside the
private migration reader and its tests."

Slice 3 also keeps core startup on the plaintext path until slice 4. Core is a
separate crate, so the open function that core calls must be public. The
current core caller uses `Database::open`. The rule cannot hold in slice 3
without wiring startup early or breaking core startup. This plan resolves the
conflict with one recorded, temporary departure from the design rule:

- Remove the public unkeyed `Database::open` and `Database::open_in_memory` from
  the storage API.
- Add exactly one public unkeyed file open,
  `open_legacy_plaintext_for_startup`, for the current core startup caller only.
  Mark it deprecated and document that slice 4 removes it. It must stay public
  because core is a separate crate. Do not expose it as `Database::open`.
- This function is a deliberate slice 3 exception to the design rule. It is
  not a general supported open path. After slice 4 removes it, the design rule
  holds for every production open path and no public unkeyed open helper
  remains. The rule applies to every other open path in slice 3.
- The keyed file path is the only supported public production open path. The
  keyed in-memory path is test-only. New code and tests use those paths, not
  the legacy helper.
- Do not add another public unkeyed open helper or caller. Do not use the
  legacy helper in tests, the CLI or new library code. Slice 4 replaces the
  core call with the keyed open path and removes the helper.
- Add a repository check that only the core startup caller uses the legacy
  helper. Stop if another caller appears.
- Do not describe the user-visible store as encrypted yet.

## Step 1: Apply the approved dependency, licence and notice gate

Do this step only after the entry gates pass.

1. Change the workspace `rusqlite` feature from `bundled` to
   `bundled-sqlcipher-vendored-openssl`.
2. Regenerate `Cargo.lock` without upgrading unrelated packages. Check that the
   added packages match the versions and licences in the spike report. Stop if
   a new package or licence appears.
3. Update `deny.toml` with the approved identifiers or scoped exceptions. Do
   not add identifiers that legal review did not approve.
4. Create the approved third-party notice file. Copy the exact licence files
   named in the report. Do not retype the texts.
5. Add the approved pointer in `NOTICE` and the approved user links. Attach the
   notice file to release assets and source archives.
6. Run `cargo deny check`. It must report `advisories ok, bans ok, licenses ok,
   sources ok`. Stop on an unexpected failure or licence finding.

## Step 2: Add the keyed open path and raw BLOB key encoding

Add one production keyed file open path and one keyed in-memory test path.
Both use the slice 2 key wrapper and the same setup code.

### Raw key encoding

The slice 2 key contains 32 raw key bytes. SQLCipher treats those 32 bytes as a
passphrase and runs PBKDF2 if they are passed directly to `Connection::key`.
That is not the approved format. Use the raw 256-bit key form instead.

- Encode the 32 bytes as lowercase hex. Build the 67-byte ASCII BLOB literal
  `x'<64 lowercase hex characters>'`.
- Keep the literal in a fixed-size buffer that clears itself on drop. Do not
  use a `String`, `Display` or `Debug` path that can expose the key.
- Pass the 67-byte literal to the safe `Connection::key("main", bytes, false)`
  method from `rusqlite`'s `codec` feature. `rekey` is always `false`.
- Never pass 32 raw bytes to `Connection::key` as a passphrase. Never build
  `PRAGMA key = ...` SQL in production code. Never log or format the key.
- Clear the literal buffer after the key call.

Tests with fixed keys must check:

- a keyed database reopens with the same 32-byte key;
- passing the same 32 bytes directly to `Connection::key` does not open it;
- the BLOB literal and `PRAGMA key = "x'<64 hex>'"` open the same test database;
- a wrong key fails with the fixed error from Step 3;
- keys do not appear in errors, `Debug` output or captured stderr.

### Cipher setup and checks

Apply the same order on every connection:

1. Open the connection.
2. Disable SQLCipher logs as in Step 3.
3. Set `temp_store = MEMORY` as in Step 4.
4. Set the raw BLOB key with `Connection::key`.
5. Set the approved cipher settings and read them back.
6. Run a key-check query before any migration or data write.
7. Map any key, cipher, format or first-read failure to the fixed error.

Pin the SQLCipher format from the spike report: `kdf_iter=256000`, page size
4096, HMAC enabled, plaintext header size 0, HMAC-SHA512 and
PBKDF2-HMAC-SHA512. Tests assert these values, the cipher version, the OpenSSL
provider and provider version. Stop if a pinned value changes.

## Step 3: Control SQLCipher stderr logs and fixed errors

SQLCipher 4.6 and later sends `ERROR` and `WARN` logs to stderr on Linux and
Windows, and to the device console on Apple platforms by default. The spike
wrong-key open printed three `ERROR CORE sqlcipher_...` lines. These lines must
not reach user terminals or test logs in production.

- Run `PRAGMA cipher_log_level = NONE` as the first statement on every
  connection. Run it before the key is set and before any page is read, schema
  migration runs or query executes. Include keyed in-memory connections and the
  future migration reader.
- Read the pragma back. It must return `NONE`. If the pragma is missing or
  fails, return the fixed error and do not continue.
- Do not use `PRAGMA cipher_log` to send logs to a file. Do not enable
  SQLCipher logging in production or tests that use production open code.
- Map wrong key, tampered ciphertext, unsupported format, cipher setup failure
  and first-read failure to one fixed unreadable-storage error. Do not include
  the raw `rusqlite` error, SQLite text, key, key hex, key identifier, path or
  message content. Do not say whether the key is wrong or the file is damaged.

Add a subprocess test. The child test performs a wrong-key open through the
production path. The parent captures the child's stdout and stderr and checks
that:

- the result is the fixed error;
- stderr has no `ERROR CORE`, `sqlcipher_` or SQLCipher log line;
- output has no key hex, key identifier, marker string or path;
- the fixed error text and `Debug` output have no raw SQLite text.

Also test that a connection sets `cipher_log_level` to `NONE` before any
keyed database page is read.

## Step 4: Add larger temporary-store tests

The spike found compile option `TEMP_STORE=2`, but runtime `PRAGMA temp_store`
started at `0`. The compile option alone is not enough. The default can still
change with compile flags or libraries.

- Set `PRAGMA temp_store = MEMORY` on every connection before key setup, as
  listed in Step 2. Read it back and require `2`.
- Map temporary-store allocation or memory failures to a fixed storage error.
  Never retry with file temporary storage. Include no raw SQLite text in the
  error.
- Add larger tests that use a deterministic workload with many messages and
  long bodies. Include an unindexed `ORDER BY` sort and FTS5 search or index
  merge. Use a small `cache_size` in the test only to make a spill more likely.
- First run a test control with `temp_store = FILE` in an isolated child process
  with its own `SQLITE_TMPDIR`. The workload must create a temporary file. If
  it does not, increase the workload until it does. This proves the test can
  observe a spill.
- Run the same workload through the production keyed path with
  `temp_store = MEMORY` in a child process with an empty `SQLITE_TMPDIR`. Check
  that the directory stays empty during and after the workload. Check that only
  the encrypted database file remains after close.
- Force an in-memory temporary allocation failure in an isolated child process.
  Use SQLite's hard heap limit or a platform memory limit. Check that the
  operation returns a fixed error, creates no temporary file, does not fall
  back to file storage or plaintext, and leaves the database readable.
- Set `SQLITE_TMPDIR` in the child environment. Do not call unsafe environment
  setters in a multithreaded test process.
- Assert compile option `TEMP_STORE=2` and `HAS_CODEC`. Stop if the compile
  option differs.

If a platform cannot force the allocation failure, record the gap and stop.
Do not claim that the memory-failure path is tested.

## Step 5: Add the shared file lock and move storage tests to a key

- Add the OS shared lock on `storage.lock` in the data directory. Use the Rust
  1.89 standard-library file locking API, so no new crate is needed.
- Create `storage.lock` with mode `0600` on Unix and create-new semantics.
  Reject a symbolic link or non-regular file. Do not delete the lock file.
- Hold the shared lock while `Database` is open. Release it on drop or process
  exit. Do not use a PID file.
- Test that two shared holders can coexist, an exclusive lock fails while a
  shared lock is held, drop releases the lock, and a dead process does not leave
  a blocking lock.
- Remove the public unkeyed `Database::open` and `Database::open_in_memory`.
  Add the single public unkeyed `open_legacy_plaintext_for_startup` function
  from the decision section and use it only in the current core startup caller.
  Add the check that no other caller uses it.
- Move existing file and in-memory storage tests to fixed test keys through
  the keyed path. Do not add new plaintext test paths except a test that proves
  the migration-reader build can read plaintext data when that reader exists.
- Add at-rest tests. Use marker strings in every message field. Check the raw
  database, WAL, shared-memory and journal files for markers and SQLite magic
  text after insert, update, delete, search and checkpoint. Check again after
  close. Check private file permissions and sidecar checks still work.
- Run all existing storage tests through the keyed path. Do not hide failures.

## Step 6: Add native platform checks, SBOM checks and release checks

- Add native macOS and Windows CI jobs for the storage tests. Keep the existing
  security crate cross-target checks. A Linux cross-target `cargo check` is not
  a substitute.
- Review CI and release timeouts and caching for the longer vendored OpenSSL
  build. Record the first-run time and the cached-run time.
- Add a Syft SPDX JSON check to CI and release as a slice 3 merge gate, not an
  entry gate. Fail if the SQLCipher or OpenSSL component is missing. Check the
  version fields against the lockfile.
- Attach the approved third-party notice file to release assets and source
  archives. Link it from the approved user pages.
- On Linux, rebuild the release binary in a fresh target directory and record
  wall time and binary size. Compare with the spike report. Stop if maintainers
  reject the new time or size.

## Step 7: Update code docs and run final checks

- Update `storage/README.md` and storage crate docs. State that the keyed open
  path exists, that the temporary public unkeyed startup compatibility function
  is removed in slice 4, and that the CLI is not wired to a key yet. State that
  the store used by the app remains plaintext until slice 4.
- Do not change `README.md`, `ROADMAP.md` or `docs/security/controls.md` to say
  the store is encrypted until startup and CLI wiring pass in slice 4.
- Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked
  -- -D warnings`, `cargo test --workspace --all-targets --locked` and
  `cargo deny check`.
- Run the storage tests on native Linux, macOS and Windows. Run the Syft check.
- Check that no key or message content appears in errors, logs, test output or
  audit details.

## Stop conditions

Stop and do not merge if any of these occurs:

- licence, notice or legal approval is missing;
- a new package or licence appears outside the approved set;
- native macOS or Windows storage tests fail or do not run;
- the Syft SBOM check fails, or the SBOM omits SQLCipher or OpenSSL or does
  not match the lockfile;
- another caller uses `open_legacy_plaintext_for_startup`, or another public
  unkeyed open helper is added;
- the raw BLOB key test fails, or 32-byte passphrase keys still open the file;
- a wrong-key open prints SQLCipher stderr lines or leaks raw error text;
- `temp_store = MEMORY` cannot be set, a plaintext temporary file appears, or
  memory failure falls back to file storage;
- the shared file lock or sidecar checks fail;
- release build time or binary size is rejected by maintainers.
