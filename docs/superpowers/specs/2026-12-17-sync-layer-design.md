# Sync Layer Design Note

Status: **Proposed draft for public review. Not approved.** This note proposes a
new `sync/` layer. It does not add the folder, crate or code. It does not
approve an architecture change, a slice or any entry gate. The slice 3 entry
gates stay open except the design amendment gate, which the
[closure checklist](../reviews/2026-12-16-slice-3-entry-gate-closure-checklist.md)
records as closed.

Approval needs a public review and a recorded Project Owner decision under
[GOVERNANCE.md](../../../GOVERNANCE.md). The prepared review request is
[2026-12-17-sync-layer-public-review-request.md](../reviews/2026-12-17-sync-layer-public-review-request.md).
Before any `sync/` folder, crate or code is added, the approval must be
recorded and the architecture document must be updated through a separate
approved change. This draft leaves
[docs/architecture/overview.md](../../architecture/overview.md) unchanged.

## Intent

Describe how a future sync layer can reconcile local mail state with a mail
provider while it keeps the existing security boundaries. The design covers
layer ownership, policy and audit checks, encrypted storage, the offline queue,
conflict handling, provider-neutral behaviour and tests.

The current architecture freeze has no `sync/` layer. The current store uses
SQLCipher encryption with a key in the OS credential store, and it does not
hold real mail. This note starts no implementation slice.

## Goals

- Keep mail servers as the authority for mailbox data. The local store is a
  cache and an offline working copy.
- Define one provider-neutral sync boundary with clear owners.
- Put every sync action under the existing core policy, audit and safe-mode
  rules.
- Keep sync away from keys, tokens, SQLite and network code.
- Make offline changes durable, ordered and safe to retry.
- Prevent silent data loss, duplicate sends and silent overwrite of mail.
- Keep real mailbox data blocked until the open slice 3 entry gates close and
  the slice 3 plan is approved.
- Test the sync rules without real mail, real credentials or real networks.

## Non-goals

- No implementation, folder, crate, database table, command or dependency in
  this note.
- No approval of slice 3 or any other open gate.
- No change to Architecture Freeze v1.0.
- No direct network access, IMAP, SMTP, Gmail, Microsoft 365 or OAuth2 code in
  `sync/`.
- No direct SQLite open, query or migration in `sync/`.
- No policy decision, capability grant or audit writer in `sync/`.
- No direct OS credential-store access or database-key handling in `sync/`.
- No background send without an explicit user action.
- No automatic AI use for conflict resolution, sorting or priority.
- No attachment sync, push notifications, server-side rules or calendar work.
- No server-side web boundary. A future web client needs its own approved
  design.
- No end-to-end encryption claim. Transport encryption and at-rest encryption
  are separate controls.

## Hard preconditions

These conditions stop sync work and real mail use. They are not optional.

1. **Architecture approval.** No `sync/` folder, crate or code may be added
   until the public design note is approved and the architecture document
   records the new layer.
2. **Encryption before real mail access.** Encrypted local storage exists and
   is verified on Linux and native macOS (ARM64 and x86_64) and Windows
   (x86_64) CI, including explicit plaintext migration and key backup,
   recovery and rotation. Slice 3 remains behind its open entry gates and is
   not approved. Until those gates close and the slice 3 plan is approved, no
   real mailbox account, OAuth token or message may be accessed or stored.
   Sync design work and tests use fixed synthetic data only. A plaintext
   production store must block sync with a fixed error.
3. **Existing mail gates.** Real providers also need the approved mail and
   identity work, including PKCE OAuth, refresh token rotation and native
   secret-store wiring. This note does not approve that work.
4. **No bypass of policy or audit.** A missing capability, failed audit write
   or safe-mode start stops the sync action before network or storage work.

## Approaches

1. **A separate `sync/` layer with a pure core (proposed).** `sync/` owns the
   provider-neutral plan: queue rules, change tracking, conflict rules and
   retry rules. `core` joins it to guarded storage, policy, audit and mail
   adapters. This keeps one clear owner and lets tests run without a network
   or real database. The cost is one new layer and an approved architecture
   change.
2. **Put sync inside `core/`.** Rejected for now. It avoids a layout change,
   but it mixes transport reconciliation and queue rules into the application
   core. The core already owns policy, audit, startup and guarded storage. A
   separate unit keeps those duties easier to test and review.
3. **Put sync in each client.** Rejected. CLI, desktop, mobile and web clients
   would each need policy, audit and queue logic. Thin clients must not decide
   policy or hold sync state. This would violate the architecture freeze.
4. **Put sync inside `mail/`.** Rejected. `mail/` owns provider protocols and
   authentication. Provider-neutral queueing, conflict rules and retries are
   shared duties. Keeping them out of adapters stops each provider from getting
   its own rules and shortcuts.

## Layer boundaries

The new layer name would be `sync/` and the proposed Rust crate name would be
`aethermail-sync`. Exact trait ownership and crate wiring wait for an approved
implementation plan.

| Area | Owns | Must not do |
| --- | --- | --- |
| `sync/` | Provider-neutral change planning, queue state rules, conflict rules, retry and backoff policy, sync checkpoints as data, result classification | Open SQLite, read the database key or OS credential store, use sockets, make policy decisions, write audit events, choose provider-specific shortcuts |
| `core/` | The sync service and startup wiring, policy checks, audit events, key access through the existing contract, calls to guarded storage and mail adapters, scheduling after an approved feature exists | Let a client or adapter skip the guard, write sync results without audit, expose raw provider errors or secrets |
| `storage/` | Encrypted tables for messages, sync state, outbox operations, tombstones and conflict records, transactions and schema migrations | Make network calls, decide policy, write audit events, store plaintext copies or tokens |
| `security/` | Capability, policy, audit and secret/key contracts and OS credential-store backend | Run sync, open mail connections, decide conflict outcomes |
| `mail/` | IMAP, SMTP, Gmail, Microsoft 365 and OAuth2 adapters, authenticated sessions, token refresh, provider change tokens and provider capability declarations | Touch local storage or the local database, make policy decisions, write audit events, call `sync/` directly, skip core |
| Clients | Show sync state, pending operations and conflicts through the core API, ask the user to act on a conflict or uncertain send | Open storage, call sync, mail, storage or credential crates directly, decide policy, hold their own queue |

The existing workspace rule stays: only `aethermail-core` may depend directly
on `aethermail-storage`. The proposed rule adds that only `core` joins `sync`,
`mail`, `storage` and `security`. `sync/` uses plain data types and ports
provided by `core`. It does not depend on provider SDKs or storage types.

### Main flow

1. A client asks the core sync service to sync one account or to queue an
   action.
2. `core` checks policy and writes the required audit event before work starts.
3. For a local read or write, `core` calls guarded storage. Existing storage
   checks and audit still apply.
4. For network work, `core` gives `sync` a snapshot of relevant local state and
   the provider capabilities. `sync` returns a plan of reads, writes, pauses
   or conflicts. It does not execute them.
5. `core` checks policy again for each planned network action, records the
   required audit event, then asks the `mail/` adapter to act.
6. `core` saves results and the new checkpoint in one guarded storage
   transaction. It records the outcome. It does not advance a checkpoint before
   the data for that checkpoint is stored.

This split lets `sync` fail closed when a provider lacks a capability or
returns an unknown state. It also keeps every side effect under `core`.

### Capabilities proposed for the sync layer

- Folders or labels, with a stable provider folder ID and a display name.
- Messages with a stable provider ID, folder membership, flags, size and
  received time.
- Change tracking with a provider cursor or equivalent state.
- Read message, list changes, fetch body and fetch metadata.
- Apply flags, move, delete and append a sent copy.
- Send a prepared outgoing message.
- Report rate limits, authentication failures and permanent errors.
- Declare optional support for partial fetch, server-side drafts, moves,
  server-side filters, push hints and duplicate-send checks.

The shared model is the contract. A provider adapter maps its own labels,
folders, UIDs, history IDs or delta links into this model. `sync` and `core`
must not contain provider-name branches for normal behaviour. Optional
features are declared. An unsupported action fails or stays unavailable. Do
not fake support with silent emulation. If emulation is wanted later, such as
copy plus delete for a move, it needs its own reviewed design, audit and
idempotency rules.

## Policy, audit and safe mode

### Policy checks

- Every sync session, network request and queued operation needs an allowed
  capability. Use `mail.sync` for reading mailboxes, synchronising mail and
  guarded local storage. Use `mail.send` before any outgoing message leaves
  the device. A queued send needs both checks at the time it is sent.
- Check policy before each network action and each guarded local change. Do not
  rely only on a check at session start. This leaves room for future policy
  changes without a bypass.
- Policy checks stay in `core`. A client cannot grant a capability. A mail
  adapter cannot grant a capability. Sync plans cannot grant a capability.
- A denied action makes no network call and no local state change, except the
  required denial audit event. Return a fixed denial error. Do not show server
  or message details in the error.
- Standard mode may allow `mail.sync` and `mail.send` as it does today. This
  design adds no new capability. If a later design splits sync capabilities,
  every new action needs its own explicit check.
- Telemetry, AI, plugins and plugins' access to mail stay denied by default.
  Sync never sends usage data.
- Consent gates apply to later features such as AI. They cannot override a
  policy deny. This design adds no consent claim.

### Safe mode

- Safe mode denies every capability. It must not start sync, schedule a
  retry, load sync state, read keys or tokens, open storage or touch the
  network.
- A queued operation stays stored and paused while safe mode is active. Safe
  mode does not run it later. After a standard-mode start, the user starts
  sync again. Policy and audit checks run again.
- If the user asks for sync in safe mode, return a fixed denial and write the
  normal denial audit event when the audit log is available. Do not read
  message content for that event.

### Audit checks and events

- Audit stays in `core` through the existing audit log. `sync/` returns
  outcomes, not audit text. `mail/` returns fixed error classes, not raw
  provider text for audit.
- Add sync audit actions in the approved implementation slice. Proposed
  actions: sync started, sync finished, sync paused, sync denied, sync failed,
  queue added, queue cancelled, queue sent, queue uncertain, conflict found,
  conflict resolved and provider error. The exact names wait for
  implementation.
- Record before a step when a failed write must stop that step: sync start,
  network fetch, queued server change, queued send, delete and conflict
  resolution. If the audit write fails, do not run the step.
- If an audit write fails after a network action has already happened, report
  a partial failure and the real state. Do not claim clean success. A send
  that the server may have accepted becomes delivery unknown, not success.
  Never replay it automatically.
- Audit details contain fixed fields only: account ID, provider type, folder
  ID or hash when needed, operation type, counts, result class, attempt number
  and duration bucket. Never log a body, subject, address list, search term,
  attachment name, token, key, full path, raw server response or message ID
  where a count is enough. Follow the existing audit rule: no keys, secrets,
  content or full email addresses.
- Do not write one event per message status poll. Record bounded summaries for
  a sync run and distinct events for security-relevant outcomes, queued user
  actions, conflicts and uncertain sends. Silent gaps in audit are not allowed
  for those outcomes.
- The audit log stays unencrypted in this design. Do not put mail content in
  it.

## Encrypted storage

- Sync does not open or query SQLite. It proposes changes. `core` calls guarded
  storage, and storage writes to the encrypted database defined by the
  encrypted local storage design.
- All sync state belongs in that encrypted database: per-account provider
  metadata, folder mapping, change cursors, last success time, outbox
  operations, tombstones, conflict records and local pending markers. Do not
  create a separate queue file, plaintext cache, log or sidecar.
- A checkpoint is valid only when written in the same transaction as the
  message data it covers. A crash must not advance past uncommitted data. A
  full resync starts from a safe point and never assumes old data is current
  after a cursor expires or a provider reports a reset.
- New tables and columns need storage schema migrations. They must join the
  encrypted storage migration copy inventory. They must also be listed in the
  compliance data inventory when that layer exists. An unknown schema version
  fails closed.
- Outbox entries store references to local message or draft records and small
  fixed fields. Do not copy or duplicate bodies in logs, audit, errors or
  plaintext files. When a send runs, `core` loads the prepared message from
  guarded storage, passes it to the mail adapter in memory, and stores the
  result. Do not write a plaintext temporary file for the message.
- Database key access stays with `core` and the key contract in `security`.
  `sync/` never sees the database key. Missing, unavailable or denied keys
  block sync with a fixed error. There is no plaintext or passphrase
  fallback.
- OAuth access and refresh tokens stay in the OS credential store through the
  existing `SecretStore` contract and the `mail/` layer. Sync never reads,
  receives, stores or logs tokens. Tokens are not row data, queue data or
  provider cursor data.
- Encrypted storage exists and is verified on Linux and native macOS and
  Windows CI. Production sync stays blocked until the open slice 3 entry gates
  close and the slice 3 plan is approved. Production sync must refuse to run
  while the store is plaintext, unreadable or waiting for migration. Fixed
  synthetic data tests may run only against isolated test stores with mock
  keys and mock adapters.
- Encryption protects data at rest. It does not protect mail while the app is
  running or against a compromised user session. Do not claim end-to-end
  encryption or that the audit log is encrypted.

## Offline queue

The outbox is a durable ordered list inside the encrypted database. It holds
user actions that need the server: send, move, delete, flag change, archive
and mark unread or read. Only actions the provider adapter declares support
for can enter the queue. Unknown actions fail before they are saved.

### Entry rules

- Queue only after explicit user action. Record who asked is not needed for a
  local single-user action, but record the account, object, operation, base
  provider version, creation time and state.
- Before queueing, check policy and audit. A send needs `mail.send` before it
  can be queued and again before it is sent. A denied send never enters the
  queue.
- A queued change shows as pending in every client. Do not show a pending
  local change as confirmed by the server. Keep the previous server value
  available so a rollback does not lose data.
- Local read views may apply the pending change as a preview. Store that it is
  a preview, not server state. If a send is pending, show it as queued, not
  sent.
- Queue full, disk full or a storage error fails the new action with a clear
  message. Do not drop or rewrite old entries silently. Do not keep the queue
  in memory only.
- Queue entries contain no raw credentials and no extra copy of the body.
  Explain why an operation waits in user-facing text without exposing remote
  content.

### Order and concurrency

- Process one operation at a time for each account. This is slower than
  parallel work, but it gives a clear order for actions on one message. A
  later implementation may add parallel work for independent accounts only
  with tests for order and shared limits.
- Keep per-account order. Do not let a later delete overtake an earlier move,
  or let a later flag change overtake an earlier send preparation. An
  operation that needs changes on the same object waits for the earlier one.
- Do not apply later operations to an object while an earlier operation on it
  is uncertain. Pause that object and show the reason.
- Each provider call gets a timeout. A timeout is uncertain until the adapter
  can prove the server did not act or can confirm the result. Local storage
  is not the authority for send acceptance.

### States, retries and failure recovery

Proposed states for each queue entry:

| State | Meaning | Allowed next action |
| --- | --- | --- |
| Pending | Saved and waiting | Start when policy and audit pass |
| In flight | Sent to the adapter and waiting for a result in this process | Finish, retry as safe, or become uncertain |
| Retry wait | A known transient failure set a next attempt time | Start again when the wait ends |
| Paused | Needs user action, policy allow or a conflict decision | Resume only after the cause is cleared |
| Uncertain | The server may have acted, but the client cannot prove the result | Reconcile; never auto-replay a non-idempotent action |
| Done | Server confirmed the result and local state is saved | No further action |
| Cancelled | User cancelled before the action reached the network | No further action |

- Retry only transient failures: offline, temporary network error, timeout
  before any bytes were sent, or a rate limit. Use bounded backoff with small
  random jitter and a maximum wait. Respect a server `Retry-After` hint when
  present, within a fixed cap. Do not spin in a tight loop.
- Do not retry an authentication, permission, invalid request, size limit or
  unsupported feature error. Pause the entry, tell the user what action is
  needed, and keep the queue intact. An expired login waits for sign-in, not a
  retry storm.
- For idempotent server changes, retry only when the adapter can safely repeat
  the operation, such as a flag set to a fixed value with a version check.
  Reconcile the object first when the result is uncertain.
- SMTP generally has no duplicate-send key. If a send is uncertain, mark it
  **delivery unknown** and pause it. Check the Sent folder when the provider
  supports a reliable check, using the prepared message identity and time.
  If the adapter cannot prove the message is absent, do not resend
  automatically. Ask the user to check Sent and choose. Record the choice and
  the reason in the audit log.
- Use a provider duplicate check when the adapter declares it. It must not be
  required for safety, because not every provider offers one. Never claim a
  message was not sent when the result is unknown.
- Before sending bytes, mark the entry in flight in storage. On crash or
  restart, an in-flight entry becomes uncertain. Reconcile where possible;
  otherwise pause for the user. Never treat a restart as proof that the send
  did not happen.
- A local action such as a pending flag change becomes done only after the
  server confirms it and guarded storage saves the new state and cursor in one
  transaction. If the server confirms but the local save fails, keep the entry
  uncertain or retry the safe local save. Do not report success until both
  parts are complete.
- Cancel is allowed only while an entry is pending, retry wait or paused
  before the network step. Once bytes may have reached the server, cancel is
  not available. Show delivery unknown instead.
- A user can discard a pending local action before it starts. Discarding it
  restores the last server-known local view. Do not discard an uncertain send
  or a deletion that may have reached the server.
- Queue entries survive restart and stay in the encrypted store. They are
  never silently expired by age. If the user deletes an account, use the
  account-deletion flow to define what happens to pending sends; that flow is
  outside this note.

## Conflicts

The mail server is the authority for mailbox data. A conflict is a local
pending action or cached state that no longer matches the provider version it
was based on. Detect it with provider change tokens, UIDs and UIDVALIDITY,
history or delta cursors, flags and version metadata where the provider offers
them. When a token expires or a provider reports a reset, discard cursor trust
and do a safe full reconcile. Never assume a missing change means no change.

### Required behaviour

- Never use silent last-writer-wins for message content, deletion or sending.
  Do not merge two different messages just because their subject or date
  match.
- Use provider IDs as the main message identity. Treat `Message-ID` as a
  useful second key, not a guarantee of uniqueness. If two messages share a
  Message-ID but differ in provider ID or content, keep both and flag the
  duplicate if it affects a send or draft.
- Message content is immutable after delivery. If the local cached content
  differs from the server for the same stable message, keep the server copy
  as authoritative. Quarantine the local copy for review if it may contain
  unsaved local data. Do not overwrite the server with it.
- A pending flag change can rebase onto a new server version only when it
  changes the same flag to the same value and does not touch content. If the
  server changed that flag to a different value after the base, pause and ask
  the user. Do not silently flip a flag back and forth.
- A pending move or archive whose base folder or version changed waits for
  review if the target moved or disappeared. Keep the message in the store
  once. Do not create a duplicate or delete the source on a stale version.
- A pending delete based on a stale version waits for review. Do not delete a
  message that was replaced, moved or changed since the user saw it. The user
  can review the new state, confirm the delete on the latest version or cancel
  it.
- A pending send whose draft changed on another client or since the user
  reviewed it does not send the changed draft. Pause it, show that the draft
  changed and ask the user to review or cancel. A send is immutable once it
  starts. Do not edit it in flight.
- If the server already applied the same change, mark the entry done after
  verification. This is not a conflict. If the server applied a different
  change, store a conflict record and pause the entry.
- A conflict record stores the account, object, operation, the two known
  versions summary, state and time. Keep it in encrypted storage. Do not store
  extra copies of message bodies outside the normal message record.
- A conflict can end in one of three ways: keep the server state and discard
  the pending action, apply the pending action again on the latest version
  after the user confirms, or ask the user to edit and queue a new action. All
  three need a policy check and an audit event where they cause a server
  change. Never resolve a conflict automatically with AI.
- Conflict records stay until resolved or the account is deleted. Do not
  auto-delete them by age. Unresolved conflicts must stay visible to the user
  and block later conflicting actions on that object.
- A resolution attempt that fails can create a new conflict. Stop after the
  failed attempt, show it and wait. Do not loop or auto-apply the same
  resolution forever.
- Provider adapters must report unsupported or ambiguous change tokens as a
  reset or error, not as "nothing changed". Fail closed on an unknown state.

## Provider-neutral behaviour

- Every mail provider follows the same model, policy, audit, queue and
  conflict rules. No provider gets a shortcut around `core` or `security`.
- Provider-specific maps stay in `mail/`: IMAP UID and UIDVALIDITY, Gmail
  history ID and label IDs, Microsoft Graph delta links and folder IDs. The
  shared sync model receives typed values and declared capabilities, not raw
  provider payloads.
- Adapters declare limits and features. The sync planner uses them to choose a
  safe page size, mark an action unavailable or pause a request. Unknown
  feature values fail closed.
- Provider errors map to a small shared set: offline, timeout, rate limited,
  auth needed, permission denied, invalid request, not found, conflict,
  unsupported and server failure. Keep raw provider text out of audit, errors
  and UI unless it is reviewed safe text.
- One account belongs to one provider adapter. Do not mix accounts or share
  credentials between accounts. Account isolation is enforced in core and
  storage queries, not in client screens.
- Adding a new provider must pass the same adapter contract tests. It cannot
  add a private write path, a secret store, a queue or a policy check.

## Testing plan

These tests apply when an approved implementation slice exists. They are not
present now.

- **Planner unit tests:** fake state snapshots and a fake adapter. Cover page
  order, checkpoint placement, unsupported actions, unknown feature values,
  rate-limit hints, reset cursors and no network side effects.
- **Queue state tests:** every allowed and blocked state change. Cover
  persistence across restart, one-at-a-time order per account, cancel before
  network, no cancel in flight, full queue, disk/storage failure, bounded
  backoff, jitter limits, permanent errors paused and no silent drop.
- **Uncertain send tests:** timeout before bytes, timeout after bytes, crash
  before and after server acceptance, lost confirmation and lost Sent check.
  Check that an uncertain send never auto-replays, stays visible and needs a
  user choice. Check that a confirmed Sent match marks it done without a
  second send.
- **Conflict tests:** stale flag change, remote move, remote delete, stale
  local delete, draft edited before send, UIDVALIDITY reset, expired history
  and delta tokens, duplicate Message-ID, server already applied change and
  repeated failed resolution. Check that content, send and delete never use
  silent last-writer-wins and that no loop occurs.
- **Policy and safe mode tests:** each sync action denied in safe mode with
  no storage, key, credential or network access. Audit failure before an
  action stops it. Queued send needs `mail.send` at send time. A policy deny
  after queueing pauses the entry without dropping it. A queued operation
  stays paused across a safe-mode restart.
- **Audit tests:** fixed detail fields, no message content, subject,
  addresses, search terms, tokens, keys, full paths or raw provider text. One
  bounded summary per run and distinct events for user actions, conflicts and
  uncertain sends. Audit failure after a send reports the real uncertain
  state.
- **Encryption tests:** scan database and sidecar files for marker strings in
  checkpoints, queue entries, tombstones and conflict records. Check that sync
  writes no plaintext queue, cache, log or temp file. Check that sync gets no
  key and that a locked or missing key blocks it. Check that a plaintext
  production store blocks sync. Use mock credential stores and test keys
  only.
- **Adapter contract tests:** one shared suite for every fake or real adapter.
  Cover capability declarations, page sizes, cursor reset, error mapping, rate
  limits, auth failures, unsupported operations, stable IDs and message
  immutability. Use a local fake server and fixed fixtures.
- **Real provider tests:** none in default CI. Real accounts are blocked by
  the encryption gate. After that gate, optional manual or approved sandbox
  tests may run with test accounts. Never put real credentials in CI logs or
  the repository.
- **Cross-platform and quality checks:** target the checks in the roadmap:
  formatting, clippy with warnings denied, tests, dependency checks, security
  scan and CodeQL. Keep no `unsafe` code. New dependencies need a licence
  review before use. `cargo audit` now has a CI job with `cargo deny`, but the
  workflow has not run yet and is not a current passing claim.
- **Docs checks after implementation:** update security controls, architecture,
  README and changelog only when a feature exists and passes tests. Keep
  current text that says sync does not exist until then.

## Open questions for public review

1. Does the proposed split keep `sync/` small enough: planning and rules only,
   with all side effects in `core`?
2. Is pausing destructive or sending actions on a stale version acceptable,
   even when a provider could technically apply them?
3. Is the conservative send rule right: never auto-retry an uncertain send
   unless the provider can prove the message is absent?
4. Should a later policy design split sync capabilities, or keep `mail.sync`
   and `mail.send` as the only gates?

## Rollout (not started)

No rollout slice starts from this note. Each future slice needs an approved
implementation plan and must pass the open gates that apply to it.

1. **Architecture and contracts.** After approval, record the `sync/` layer in
   the architecture document. Define provider-neutral data types, adapter
   contracts and fake adapter tests. No real provider and no real mail.
2. **Encrypted sync state.** Using the existing verified encrypted storage,
   add encrypted tables, migrations, inventory entries and guarded storage
   methods. No network yet.
3. **Read-only sync.** Add planning and guarded fetch with a fake adapter and
   fixed synthetic data. Add cursor and checkpoint tests.
4. **Offline actions and conflicts.** Add the durable queue, pause and conflict
   records, user-visible resolution and audit. Test every crash state.
5. **Outbound queue.** Add queued send with `mail.send`, uncertain-delivery
   handling and provider duplicate checks where supported.
6. **Real provider adapters.** Add provider adapters only after their own
   design, authentication and encryption gates pass. Run opt-in acceptance
   tests with test accounts. Update security controls and docs only after
   verified results.

This note closes no gate. In particular, slice 3, the D1–D5 licence and notice
decisions, the OpenSSL provider review, the `cipher_memory_security` decision,
the native macOS and Windows spike runs, the slice 2 merge and the slice 3
plan approval remain open. The draft `sync/` layer is not approved and no
`sync/` folder exists.
