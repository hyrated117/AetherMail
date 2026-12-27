# Notice candidates generated from Cargo.lock

> **Machine-generated from Cargo.lock. Do not edit by hand. Run `python3 scripts/check-licence-packet.py --write`.**
>
> This is a machine-generated review aid. It is not a notice file, legal
> advice or approval. The [release-crates.csv](release-crates.csv) and
> [lockfile-only-crates.csv](lockfile-only-crates.csv) inventories are
> checked against Cargo.lock.

## Summary

| Item | Count |
| --- | ---: |
| Third-party package entries in `Cargo.lock` | 375 |
| Existing packet inventory rows | 375 |
| Matched name/version pairs | 375 |
| Lockfile pairs absent from the packet inventories | 0 |
| Packet versions absent from `Cargo.lock` | 0 |

## Notice candidates absent from the existing packet inventories

No candidate is absent from the existing packet inventories.

## Packet versions absent from `Cargo.lock`

No packet version is absent from `Cargo.lock`.

## Limits

- This check compares package names and versions with `Cargo.lock`.
- It does not decide which packages link into a release binary or which
  licence text is required.
- Matching a packet row does not approve it or confirm that the
  inventories cover the current release tree.
- The current drift is pinned in `known-drift-baseline.json`.
  `--write` does not update that pin.
- Release target and feature changes still need a separate review before
  decisions D1-D5 can close.
