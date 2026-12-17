# rsqlite-vfs Licence File Gap

Date: 2026-12-17

Status: **Evidence note only. No decision is recorded. This note approves
nothing.**

This note records where the MIT licence text for `rsqlite-vfs 0.2.0` exists
and why the crate archive has no licence file.

## Crate archive

- Archive: `rsqlite-vfs-0.2.0.crate` from
  `https://static.crates.io/crates/rsqlite-vfs/rsqlite-vfs-0.2.0.crate`.
- SHA-256:
  `353b74f9810d5b085b6c42c9d86a5f0fdb795553235cdd48753b32e3809d18a7`.
  This matches `inventory/lockfile-only-crates.csv` and the `Cargo.lock`
  checksum.
- The archive contains `.cargo_vcs_info.json`, `Cargo.lock`, `Cargo.toml`,
  `Cargo.toml.orig`, `README.md`, `examples/implement-a-vfs.rs` and files
  under `src/`. It contains no `LICENSE` file.
- The archive `Cargo.toml` declares `license = "MIT"`, sets
  `repository = "https://github.com/Spxg/sqlite-wasm-rs"`, and lists
  `"LICENSE"` in `include`.
- `.cargo_vcs_info.json` records git commit
  `3d8318430bacd7d6a1aafdf5b5e54fb0fee8d451` and
  `path_in_vcs = "crates/rsqlite-vfs"`.

## Upstream repository at the recorded commit

- The repository root has `LICENSE` at commit
  `3d8318430bacd7d6a1aafdf5b5e54fb0fee8d451`. The file starts with
  `MIT License` and `Copyright (c) 2024 Spxg`.
- Raw file URL:
  `https://raw.githubusercontent.com/Spxg/sqlite-wasm-rs/3d8318430bacd7d6a1aafdf5b5e54fb0fee8d451/LICENSE`.
- SHA-256 of the raw file:
  `e1c1975c3474cce31722836f101a40ffaf1cc784e4d2f38ce3e77b9712934e78`.
- The `crates/rsqlite-vfs` directory at that commit has `Cargo.toml`,
  `README.md`, `examples`, `src` and `tests`. It has no `LICENSE` file.

## What this means for D4

- The MIT licence text exists in the upstream repository root, but the
  published crate archive does not include it.
- The crate is not in the Linux, macOS or Windows release graph.
- D4 remains open. This note records evidence only. It does not approve
  inclusion, exclusion or any licence text.
