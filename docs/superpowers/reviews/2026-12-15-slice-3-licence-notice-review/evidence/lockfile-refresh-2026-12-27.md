# Licence packet refresh record

Date: 2026-12-27

Status: **Evidence record only. No decision is recorded and no approval is
given. All open gates stay open.**

## Source

- Repository branch `freebuff/7e7ed2226c5739699d3000d2`, commit `165252f`.
- `Cargo.lock` was not changed. It contains 375 third-party packages.
- The packet inventories were replaced with data from those 375 packages.
- Licence files were copied byte for byte from the cached `.crate` archives.
- Every archive SHA-256 was checked against its `Cargo.lock` checksum.
- `python3 scripts/check-licence-packet-inventories.py` repeats and audits this
  refresh. It checks the four inventories, every archive checksum and all
  licence file bytes. Use `--write` to regenerate the packet.
- The ten missing-licence-file gaps are recorded in
  [`inventory/known-missing-licence-files.json`](../inventory/known-missing-licence-files.json).
  The check fails on a new gap or a stale record. The record approves no
  treatment.
- Release targets were measured with `cargo tree --locked` for
  `x86_64-unknown-linux-gnu`, `x86_64-apple-darwin` and
  `x86_64-pc-windows-msvc` using `-p aethermail-app --edges normal`.
  Bundled source reachability was checked with `--edges normal,build` for
  `sqlcipher-src` and `openssl-src`.

## Result

| Item | Count |
| --- | ---: |
| Third-party packages in `Cargo.lock` | 375 |
| Release components in the refreshed packet | 273 |
| Lockfile-only packages in the refreshed packet | 102 |
| Missing package/version rows | 0 |
| Stale package/version rows | 0 |

The old packet had 143 matched release rows, four lockfile-only rows, 232
missing lockfile rows and four stale packet rows. The refresh removes that
known drift. It records facts only and decides nothing.

## Version changes for the SQLCipher and OpenSSL paths

| Package | Old packet version | Refreshed version |
| --- | --- | --- |
| `sqlcipher-src` | `421.0.0+sqlcipher-4.21.0-sqlite-3.54.1-libtomcrypt-1.18.2` | `420.0.0+sqlcipher-4.20.0-sqlite-3.54.1-libtomcrypt-1.18.2` |
| `rusqlite` | `0.44.0` | `0.43.0` |
| `libsqlite3-sys` | `0.41.0` | `0.40.0` |
| `sqlite-wasm-rs` | `0.7.0` | `0.6.3` |
| `openssl-src` | `300.6.1+3.6.3` | `300.6.1+3.6.3` |
| `openssl-sys` | `0.9.118` | `0.9.118` |
| `rsqlite-vfs` | `0.2.0` | `0.2.0` |

`thiserror 2.0.21` and `thiserror-impl 2.0.21` are release components in the
refreshed trees. `thiserror 1.0.69` and `thiserror-impl 1.0.69` are
lockfile-only packages.

## Missing licence files in crate archives

The refreshed inventories mark ten packages with no licence-like file in their
crate archive:

- Release component: `bitcoin_hashes 0.14.101` (`CC0-1.0`).
- Lockfile-only packages: `r-efi 5.3.0` and `7.2.0`
  (`MIT OR Apache-2.0 OR LGPL-2.1-or-later`), `ratatui-termina 0.1.0`,
  `rsqlite-vfs 0.2.0`, `valuable 0.1.1`, `vtparse 0.6.2` and
  `wezterm-input-types 0.1.0` (`MIT`), and `winapi-i686-pc-windows-gnu 0.4.0`
  and `winapi-x86_64-pc-windows-gnu 0.4.0` (`MIT/Apache-2.0`).

These are factual gaps for decision D4. This record selects no treatment and
records no decision.
