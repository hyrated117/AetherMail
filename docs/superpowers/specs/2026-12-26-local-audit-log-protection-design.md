# Local Audit Log Minimisation and Integrity Design

Status: **Implemented in part. The v2 schema, hash chain, checkpoints, sealed
segments, rotation, retention, v1 reader and `aethermail audit verify` are in
the code. Account tag storage and account-scoped export are not implemented.
The audit log stays plaintext with restricted permissions. This note changes
no gate status.**

Date: 2026-12-26

## Intent

Keep a useful local audit trail without sensitive mail data. Set limits for
old entries. Detect damage and simple edits. The audit log must still open
before storage and work in safe mode. The design also supports account-scoped
audit export from the
[compliance layer design](2026-12-15-compliance-layer-design.md) without
writing an account ID, email address or folder name to the log.

## Decision

- Keep the audit log as its own JSON Lines file outside SQLite.
- Minimise new records. Use a versioned schema with fixed values, one optional
  random account tag and no free-form details.
- Store a random 128-bit tag for each account only in the encrypted database.
  Account-scoped events include this tag so account export can select them.
- Do not encrypt the active log in this design. Safe mode must not call the
  credential store, and audit must open before storage. A separate audit key
  would add a second key backup, recovery and rotation lifecycle. The reduced
  log still shows event time, event type and an opaque tag on account events;
  record this as residual risk.
- Add a hash chain and checkpoints for change detection. A hash is a fixed
  fingerprint of record bytes. Each record includes the hash of the prior
  record. A checkpoint is a small file that records the confirmed end of the
  log. This is not tamper-proof storage. A local user who can rewrite files
  can rebuild both. It detects damage, missing lines and simple edits. It does
  not stop a local administrator.
- Keep entries by size and age. Delete only whole sealed segments.
- Leave old v1 lines unchanged. They leave under retention. New records use v2.

If event time and type must stay hidden from someone who copies the files,
write a separate encryption design later. Do not reuse the database key
without a safe-mode solution.

## Record format

Each line is one v2 JSON object. Write compact JSON with fields in table order.
Readers reject an unknown version, an unknown event name or an extra field.

| Field | Content |
| --- | --- |
| `v` | Schema version. Use `2`. |
| `seq` | One increasing number across all v2 segments. Never reuse a number. |
| `time` | UTC time to the whole second. |
| `event` | Fixed event name, such as `app_started`, `storage_read`, `storage_denied`, `key_failure` or `migration_completed`. |
| `account` | Optional random account tag as 32 lowercase hex characters. Omit it for global events such as `app_started`, `key_failure` and multi-account migration. |
| `result` | Fixed value: `started`, `ok`, `denied` or `failed`. |
| `reason` | Optional fixed code, such as `safe_mode`, `key_missing`, `storage_unreadable` or `io_failed`. |
| `count` | Optional bucket: `0`, `1`, `2_10`, `11_100` or `over_100`. |
| `prev` | Hash of the prior record. The first v2 record uses 64 zeroes. |
| `hash` | SHA-256 hash of the constant `aethermail-audit-v2`, a newline, `prev`, a newline and the exact bytes of the other fields in fixed order. |

The `account` field is the only account link. Generate its tag from
operating-system random bytes when the account is created. Store it only in
the encrypted database with the account. Never derive it from an email
address, local account ID, provider ID, key or other value. Never reuse a tag,
even when an account ID is reused. Do not show the tag in the interface. A
plain hash of an account ID or address is not a safe tag.

The tag is pseudonymous, not anonymous. It links events for one account in the
plaintext log and shows how often that account is used. Someone who reads only
the log cannot learn the account from the tag alone. Deleting an account
deletes its stored tag from the active database. Old lines may keep the opaque
tag until retention. A database backup or copy made before deletion can still
link the tag to the account.

Do not add folder, message, draft or attachment identifiers. Do not store
addresses, subjects, bodies, search terms, paths, tokens, keys, raw OS or SQL
errors, or server responses. Use an existing maintained hash library. Do not
write a custom hash or cipher.

New event names, result values and reason codes need review in `security`.
Replace the free-form `detail` field for v2. Keep the v1 reader for old lines.

### Account-scoped export

The compliance layer opens storage in standard mode through the core service
and reads the account's stored tag. It includes only v2 events with that tag
in the account-scoped audit set for the export. Global events and legacy v1
lines have no tag and stay out of that set. Do not use old free-form `detail`
text to infer an account. Account export policy, consent and file format stay
in the compliance design.

## Segments, rotation and retention

- Keep the active file as `audit.jsonl`. Sealed files use increasing names
  such as `audit-000001.jsonl`. Never reuse a segment name. The checkpoint
  file is `audit-checkpoint.json`.
- If `audit.jsonl` holds v1 lines at the first v2 start, rename it to
  `audit-v1.jsonl` without changing its bytes and start a new active file.
  Verification reads it as legacy data and does not include it in the v2
  chain.
- Keep the current `0600` file mode, `0700` new-directory mode and symlink
  checks on Unix.
- In standard mode, rotate before an append when the active file has a record
  and either it is at least 1 MiB, or its first record is at least 24 hours
  old. Do the same check at standard startup. A sealed segment is a full,
  closed file. Safe mode does not rotate; the next standard start applies the
  limit.
- Run retention at standard startup and after each rotation. Keep at most 4
  sealed segments. Delete the oldest sealed segment when there are more than
  4 sealed segments, or when its newest record is at least 30 days old. Count
  `audit-v1.jsonl` as one sealed segment and use its last change time for age.
  Never delete the active segment.
- Delete a whole sealed segment only. Never rewrite a surviving record. Write
  the checkpoint change before removal, then delete the file and sync the
  directory. A segment at or below the retired marker is a pending delete and
  is not part of the kept set.
- Create the checkpoint on the first v2 start before the first append. It
  starts with next segment number `1`, no kept segment, a zero retired marker
  and a zero confirmed head.
- Replace the checkpoint by a temporary file, rename and sync the directory.
  Rotate by renaming the full active file to the next sealed name, then
  creating a new empty active file. Update the checkpoint after rotation.
- A crash can leave an extra sealed segment, no active file or records after
  the last checkpoint. Startup checks the chain without a key. If the chain is
  continuous, standard startup updates the checkpoint and creates a missing
  active file. Safe mode creates a missing active file after the same check
  but does not update the checkpoint or delete files. If the chain is not
  continuous, fail closed.
- A failed delete leaves the segment at or below the retired marker. Show a
  fixed warning and delete it at the next standard start. A crash can leave
  the same state. Do not lose or shorten a live segment.

These limits are fixed for the first implementation. A later setting must
have a lower and upper bound.

## Change detection

- The checkpoint records its format version, the next segment number, the last
  retired sequence number and hash, each kept v2 segment with its first and
  last sequence number and last hash, and the last confirmed active head
  (sequence number and hash).
- Update the checkpoint at rotation, retention, standard startup recovery and
  clean shutdown. Do not update it on every append, because that adds a second
  flush to each guarded action.
- After the first v2 start, a missing or invalid checkpoint is an error.
  Verification, audit append and standard startup fail with a fixed error. Do
  not rebuild it from the current files.
- The `aethermail audit verify` command reads v2 segments in order. It checks
  the schema, sequence continuity, each `prev` value, each record hash, the
  kept segment list and the retired marker. It needs no key or database and
  can run in safe mode. A missing kept segment is an error. An unlisted sealed
  segment above the retired marker is part of the unconfirmed tail and passes
  only when the chain is continuous. A segment at or below the retired marker
  is a pending delete and is ignored.
- The command reports a fixed result or the first failing segment, line number
  and fixed reason code. It prints no record content or path.
- Verification reports records after the last checkpoint as an unconfirmed
  tail. It can check their internal chain but cannot detect removal of the
  last uncheckpointed records.
- A partial or corrupt line is an error. Verification reports it. Do not skip
  it, append after it or rewrite it automatically. Audit append stays blocked
  in every mode, and standard startup fails closed with a fixed error, until
  the line is repaired. The read-only verify command can still show the
  error.
- A local user who can rewrite files can also rewrite the checkpoint and
  recompute the chain. Full deletion of all files is not prevented. This
  design claims change detection, not tamper-proof or remote audit storage.

## Ownership and safety rules

- `security` owns the event schema, account tag format, hash chain, checkpoint
  types and verifier.
- `storage` will store the random tag with the account in the encrypted
  database and return it only through guarded core access. This is not
  implemented yet and needs a schema migration with the compliance export work.
- `core` owns rotation, retention, startup order and the audit-before-storage
  rule. Passing the account tag to the audit writer is planned with the
  compliance export work; the current writer emits global, untagged events and
  never passes the raw account ID or address. If a future account-scoped event
  cannot get a valid tag, the action must fail closed and record a global
  denial when the log is writable.
- `app` keeps `audit` as the reader and includes `audit verify`.
- Safe mode appends global minimised v2 records without a key or storage
  access. It does not add an account tag, rotate, delete or update checkpoints.
- If an audit append fails, the guarded action still does not run. A rotation
  or checkpoint failure must never drop or rewrite existing records.

## Out of scope

- Encryption of the active or sealed log, and a separate audit key lifecycle.
- Remote, central, immutable or write-once audit storage.
- Manual clearing of the audit log, retention settings or a settings screen.
- Selection of legacy v1 lines or global untagged events for account-scoped
  export, or inferring an account from old free-form details.
- Mail sync, AI and other future event names before their designs exist.
- Protection against a local administrator with full control of the user's
  files.

## Implementation status

1. Done in `security`: the v2 schema, fixed event values, optional account tag
   format validation (reader side only), hash chain, checkpoint types and the
   verifier. Tests cover edits, missing lines, reordering, truncation, corrupt
   lines, bad checkpoints and crash states. The writer does not emit account
   tags.
2. Done in `core` and `app`: sealed segments, rotation at 1 MiB or 24 hours,
   retention of at most four sealed segments and 30-day old segments, the v1
   rename, guarded append rules and `aethermail audit verify`. Safe mode does
   not rotate, delete or update an existing checkpoint; it creates only the
   initial checkpoint on the first v2 start so a later standard start can
   verify the log. Not started: encrypted account tag storage in `storage`,
   account tag filtering and account-scoped compliance export. These wait for
   the compliance export work.
3. Done: user docs and `docs/security/controls.md` describe the implemented
   subset. Local tests passed; the new checks have not run in GitHub CI for
   this change.

This note approves no gate.
