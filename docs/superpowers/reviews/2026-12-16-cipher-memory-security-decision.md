# `cipher_memory_security` Entry-Gate Decision Note — Slice 3

Status: **Open — recommendation only. No decision is recorded.**

Date: 2026-12-16

This note covers one slice 3 entry gate. Maintainers must decide the
`cipher_memory_security` setting before slice 3 starts. The slice 3 plan also
checks the decision before Step 2. If the setting is disabled, the plan
requires a written reason.

## What the option controls

The pinned build is SQLCipher 4.20.0. SQLCipher always locks and wipes its
internal allocations for cryptographic operations, including key material.
`PRAGMA cipher_memory_security = ON` extends locking and wiping to all memory
allocated by SQLCipher. This includes the page cache, row values and SQLite
temporary data. Slice 3 sets `temp_store = MEMORY`, so SQLite temporary data
stays in process memory.

SQLCipher disables this extended option by default because of its performance
cost. Once enabled, it applies for the lifetime of the process and cannot be
turned off.

The option does not cover memory outside SQLCipher, such as Rust copies,
platform libraries, swap, hibernation, core dumps or a compromised user
session. Slice 2 still clears its owned key text and key buffers, and slice 3
must clear the BLOB literal buffer. Those controls are separate from this
setting.

## Trade-offs

### Enabled (`ON`)

Benefits:

- SQLCipher tries to prevent decrypted pages and temporary values from moving
  to swap.
- SQLCipher wipes each SQLite allocation before it is freed. This reduces
  decrypted mail data left in freed memory.
- It covers SQLite page cache and temporary memory used by sorts and FTS5.

Costs and limits:

- Every SQLite allocation and free performs a lock or unlock and a wipe. This
  can add CPU cost and latency. The pinned SQLCipher release notes give no
  small fixed cost.
- AetherMail has no benchmark yet for large mailboxes, full-text search,
  migrations or large attachments. Do not assume the cost is small.
- Memory locking can fail under operating-system limits or memory pressure.
  A failed lock does not prove that the memory is protected.
- The setting is process-wide and cannot be turned off after it is enabled.
  Every SQLite connection in the process is affected.
- An older Windows problem caused a stack overflow when a lock failed during a
  log write. SQLCipher 4.18.0 fixed this, and the pinned 4.20.0 includes the
  fix. Lock limits are still a separate limit.

### Disabled (`OFF`, the SQLCipher default)

Benefits:

- No added lock, unlock and wipe cost on every SQLite allocation.
- No new dependence on operating-system memory-lock quotas.
- Keeps the vendor default and makes no unsupported claim of full memory
  zeroization.
- SQLCipher still protects its internal cryptographic allocations, and the
  Rust key buffers are still cleared.

Costs and limits:

- Decrypted page-cache pages and SQLite temporary values can remain in freed
  memory.
- The operating system can write those pages to swap or a hibernation file.
- A memory dump can contain decrypted mail data. Full-disk encryption and
  operating-system memory protection may reduce this risk, but the project
  must not assume they are always present.

## Evidence limits

- The SQLCipher build spike ran on Linux x86_64 only (Ubuntu 24.04.5 LTS,
  2 vCPU, Rust 1.100.1). It measured release build time and binary size. It did
  not run a runtime benchmark with `cipher_memory_security` enabled.
- Native macOS and Windows spike runs are not done. No native lock-limit or
  latency measurements exist for those platforms.
- No benchmark or lock-limit check is recorded in this repository yet.

## Recommendation

**Keep `cipher_memory_security` disabled for slice 3.** Record this reason:

> Slice 3 provides encryption at rest. SQLCipher already protects its internal
> cryptographic allocations, and the Rust key buffers are cleared. Enabling
> the extended option adds a cost to every SQLite allocation, depends on
> operating-system lock limits, and affects the whole process for its lifetime.
> The project has no performance measurement for mail and FTS5 workloads yet.
> Slice 3 should document the remaining memory and swap limits. Revisit this
> setting only after measured native Linux, macOS and Windows benchmarks and a
> new decision.

This recommendation does not approve the entry gate. It also does not approve
slice 3 or claim that memory is protected from a compromised user session.

## Decision to record

Decision: **Open. Not selected.** Circle one after review.

- [ ] **OFF** — keep the SQLCipher default. Use the written reason above, or
      record a replacement reason.
- [ ] **ON** — enable `PRAGMA cipher_memory_security = ON` in Step 2 after the
      cipher settings and before the key-check query. Read the value back.
      Add tests and record native benchmark results and lock-limit checks. A
      failed set or readback is a cipher pragma failure and maps to the fixed
      `Unreadable` error under the slice 3 plan.

- Maintainer: ____________________________________
- Date: __________________________________________
- Scope or version reviewed (this decision note and commit):
  ____________________________________________________________
- Evidence link (review comment, issue or record):
  ____________________________________________________________
- Outcome in the reviewer's own words:
  ____________________________________________________________
- Decision: OFF / ON
- Written reason (required for OFF):
  ____________________________________________________________
- Benchmark or review link (required for ON):
  ____________________________________________________________
- Notes or conditions:
  ____________________________________________________________

After review, link the completed record from the provider review or the
entry-gate record. Update this note's status only after the record is complete.
No decision is recorded now.

## Sources

- [Slice 3 entry-gate closure checklist](2026-12-16-slice-3-entry-gate-closure-checklist.md)
- [SQLCipher API: `cipher_memory_security`](https://www.zetetic.net/sqlcipher/sqlcipher-api/#cipher_memory_security)
- [SQLCipher changelog](https://github.com/sqlcipher/sqlcipher/blob/master/CHANGELOG.md)
  — 4.5.0 process-lifetime behavior and 4.18.0 Windows log-write fix.
- [SQLCipher issue 619](https://github.com/sqlcipher/sqlcipher/issues/619) —
  the Windows lock-failure recursion in older releases.
- [Slice 3 plan](../plans/2026-12-15-encrypted-local-storage-slice-3-plan.md)
- [Encrypted local storage design](../specs/2026-12-15-encrypted-local-storage-design.md)
- [OpenSSL provider review](2026-12-15-openssl-provider-review.md)
