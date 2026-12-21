# D1 Narrow Exception Dry Run

Date: 2026-12-17

Status: **Dry test record only. No decision is recorded. No change is approved.**

This note records a scratch test of the D1 recommendation: allow
`BSD-3-Clause`, `blessing` and `WTFPL` only for `sqlcipher-src`, and keep the
global allow list unchanged.

## Setup

- Scratch copy from local commit `6fcd5d0` under the ignored
  `target/d1-test-6fcd5d0` folder.
- One line in root `Cargo.toml`: the `rusqlite` feature `bundled` becomes
  `bundled-sqlcipher-vendored-openssl`.
- `cargo fetch` updated `Cargo.lock`. On 2026-12-17, the unlocked fetch
  resolved `sqlite-wasm-rs 0.7.1` and added
  `sqlcipher-src 422.0.0+sqlcipher-4.22.0-sqlite-3.55.0-libtomcrypt-1.18.2`
  as well. `cargo update -p sqlite-wasm-rs --precise 0.7.0` removed that
  extra version and matched the packet's seven added packages:
  `openssl-src 300.6.1+3.6.3`, `openssl-sys 0.9.118`, `rsqlite-vfs 0.2.0`,
  `sqlcipher-src 421.0.0+sqlcipher-4.21.0-sqlite-3.54.1-libtomcrypt-1.18.2`,
  `sqlite-wasm-rs 0.7.0`, `thiserror 2.0.21` and `thiserror-impl 2.0.21`.
- Scratch `deny.toml` added this entry under `[licenses]`:

  ```toml
  exceptions = [
      { name = "sqlcipher-src", allow = ["BSD-3-Clause", "blessing", "WTFPL"] },
  ]
  ```

  The global `allow` list stayed `Apache-2.0`, `MIT` and `Unicode-3.0`.
- Tool: `cargo-deny 0.22.3` with `cargo 1.100.1`.

## Result

`cargo deny check licenses` printed `licenses ok` and exited 0.

## Limits

- This is a scratch dry run only. It changes no repository file.
- It does not approve D1 or any other decision.
- A fresh unlocked fetch on 2026-12-17 resolved `sqlite-wasm-rs 0.7.1` and
  `sqlcipher-src 422.0.0+sqlcipher-4.22.0-sqlite-3.55.0-libtomcrypt-1.18.2`.
  The packet snapshot uses `sqlite-wasm-rs 0.7.0` and
  `sqlcipher-src 421.0.0+sqlcipher-4.21.0-sqlite-3.54.1-libtomcrypt-1.18.2`.
  Reviewers may want to note this if the lockfile is regenerated.
