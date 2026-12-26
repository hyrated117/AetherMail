# Encrypted Mailbox Export and Import Design

Status: **Proposed design for review. Not approved. No code is added.** This
note approves no gate and changes no control status. Real mailbox accounts and
messages stay blocked until the open slice 3 entry gates close and the slice 3
plan is approved under the
[closure checklist](../reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md).

Date: 2026-12-26

## Intent

Define a portable encrypted archive for one local account. A user can move an
account to another device, keep a copy for disaster recovery, or meet a data
portability need. This is separate from key backup: key backup restores access
to the current database, while this archive carries a readable account copy
under its own passphrase.

This note fits the account export in the
[compliance layer design](2026-12-15-compliance-layer-design.md) and its future
encrypted export option. It does not replace that design, approve plaintext
export or approve any compliance claim.

## Scope and content

- Export one local account: account metadata, folders, messages, drafts,
  attachment metadata, applicable local settings, consent records and
  account-scoped audit events allowed by the compliance and audit designs.
- Never include OS credentials, OAuth tokens, the database key, key
  identifier, session secrets, internal file paths or raw OS errors.
- The plaintext payload uses the compliance export format with its own format
  version and app version. It stays in memory only. Do not write a plaintext
  temp file, cache or log.
- Import is account-scoped. It may add an account only when its local account
  id and record ids do not conflict. It never merges into or overwrites an
  existing account. A conflict fails closed.
- This note adds no remote service, cloud backup, key escrow or automatic
  upload. The user keeps the archive and passphrase.

## Archive format and cryptography

- Use a versioned container with a fixed magic value, format version, key
  derivation parameters, salt, nonce, ciphertext length and AEAD identifier.
  Authenticate the clear header as associated data so a change to any field
  fails.
- Use Argon2id for passphrase key derivation and XChaCha20-Poly1305 for
  authenticated encryption, matching the existing key backup choice and using
  the same maintained libraries. Do not add a custom cipher, hash or format.
- The first format uses at least the tested Argon2id baseline from key backup.
  Store parameters in the header and reject unknown, weaker or out-of-range
  values. A parameter change needs a format version bump and review.
- Draw every salt and nonce from operating-system random bytes. Never reuse a
  key and nonce pair. Do not compress the payload, which avoids compression
  side channels and expansion attacks.
- Read the passphrase from standard input or a hidden terminal prompt on
  standard error. Never accept it as a command-line argument or environment
  value. Do not echo it. Clear owned buffers with zeroizing wrappers where the
  library supports it. Do not claim protection from swap, core dumps or a
  compromised session.
- Set a fixed maximum archive size and payload counts, and reject an oversized
  file before allocation. Reject a bad magic value, unknown version, wrong
  header length, truncated ciphertext, wrong passphrase, failed tag or invalid
  payload with fixed errors. A wrong passphrase and a damaged file must not
  expose which check failed.

## Export flow

- Run only in standard mode after the core policy and audit checks, using the
  dedicated local-data export capability from the compliance design, not
  `mail.sync` as a shortcut.
- Read a consistent account-scoped snapshot through guarded storage. Bind the
  archive to the selected account and its format version. Count records so the
  import check can compare them.
- Create a sibling temporary file with create-new semantics and mode `0600` on
  Unix. Reject symbolic links and non-regular targets. Write the archive,
  flush it, close it, then rename it into place. Refuse to overwrite an existing
  file unless the user explicitly confirms.
- On failure before the rename, remove the temporary file. On a cleanup
  failure, report a fixed error and do not claim success. Deleting a file does
  not guarantee physical erasure from backups, snapshots or free space.
- Record export started, completed, failed and denied events with fixed fields
  and counts only. Never log the passphrase, account address, message content,
  audit details or full path. If the final audit write fails after the rename,
  report a fixed failure and say that the archive may exist; do not claim
  success.

## Import and restore check

- Run only in standard mode through `core`, under the same local-data capability
  and audit guard. Safe mode denies import before reading a file, passphrase,
  key or storage.
- Read the archive only from a regular file. Reject symlinks and paths outside
  the selected file. Read the passphrase from standard input, never arguments.
- Decrypt in memory only after header and parameter checks pass. Validate the
  payload schema, version, account scope, counts, references and duplicate ids
  before any database write. Reject an unknown format or unexpected extra
  field.
- Apply the account in one guarded storage transaction. Insert rows through the
  normal schema, keys, FTS5 triggers and constraints. Before commit, verify
  row counts, foreign keys, SQLite integrity and FTS5 integrity for the staged
  data. Any failure rolls back and leaves existing accounts unchanged.
- Do not use a full database file swap for import. SQLite rollback protects a
  crash during the transaction. On the next start, storage recovery leaves the
  old state or the committed account, never a partial account.
- After commit, open the account through the normal core read path and confirm
  its counts and search index. If the completion audit write fails, report a
  fixed failure and do not claim clean success. A fixed conflict error covers
  an existing account id or record id. Do not overwrite, merge or auto-rename
  ids.
- Record import started, completed, failed and denied events with counts and
  fixed outcomes only. No passphrase, archive path, content, address or token
  goes into audit details, logs or errors.

## Key, audit and safe-mode limits

- The archive never contains or restores the database key or OS credential
  entries. Import encrypts the data with the target database key through
  normal storage startup. Database key rotation does not invalidate an
  archive; the archive passphrase is independent.
- Export and import are separate from key backup and recovery commands. Losing
  the passphrase makes the archive unreadable. Losing the archive leaves the
  local database unchanged. Recovery from both losses needs separate backups.
- Account-scoped audit events follow the
  [local audit log design](2026-12-26-local-audit-log-protection-design.md)
  and compliance design. Do not include global events or legacy untagged lines
  in an account export until that design supports them.
- This is not end-to-end encryption. It protects the archive file at rest. It
  does not protect a live session, a compromised user account, malware, a
  keylogger or a stolen passphrase. It makes no compliance or legal claim.

## Tests and rollout

- Fixed synthetic account data only. No real mailbox data, tokens or network
  calls in default CI. Real mail waits for the open gates and plan approval.
- Test round trips, wrong passphrase, tampered header, ciphertext and tag,
  truncation, unknown versions, weak Argon2id values, oversized input, no
  compression, stdin-only passphrase, temp cleanup, symlink and overwrite
  refusal, account and record conflicts, transaction rollback, crash restart,
  FTS5 rebuild, account scoping and zero file, key or credential access in
  safe mode.
- Check that the archive bytes contain no known database key, marker text or
  token, and that logs, audit files and errors contain no passphrase or path.
  Check that database key rotation does not affect export or import.

Implementation slices (not started):

1. Add the versioned container and passphrase format in `security`, with
   tamper, bounds and format tests.
2. Add guarded account export and transactional import through `core` and
   `storage`, including restore checks and fixed errors.
3. Add thin CLI commands, docs and control updates only after tests pass.

This note starts none of these slices and approves no gate.
