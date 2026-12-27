#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Check full SPDX SBOM coverage against Cargo.lock and the release inventory.

The check compares every release component in release-crates.csv with
Cargo.lock and with a Syft SPDX JSON SBOM. It checks each release component's
version against Cargo.lock and the SBOM, and its declared licence against the
release inventory. It also checks that every third-party Cargo.lock package is
in the SBOM, and fails on missing, duplicate, extra or mismatched entries.
Syft document root and non-Cargo packages are ignored. Workspace packages
from Cargo.lock may appear in the SBOM but are not release components.
Syft writes licenseDeclared as NOASSERTION for Cargo crates, so run
scripts/enrich-spdx-licences.py first when the SBOM comes from Syft.
This check records no approval and changes no gate decision.
"""

from __future__ import annotations

import argparse
import sys
from collections import defaultdict
from pathlib import Path

sys.dont_write_bytecode = True

import spdx_sbom as sbom

ROOT = sbom.ROOT
DEFAULT_INVENTORY = sbom.DEFAULT_INVENTORY


def check(
    cargo_lock: Path,
    inventory: Path,
    spdx_json: Path,
) -> tuple[list[str], int, int, int]:
    third_party, workspace = sbom.load_lock(cargo_lock)
    release = sbom.load_release_inventory(inventory)
    document = sbom.load_document(spdx_json)
    entries = sbom.cargo_packages(document, spdx_json)

    third_by_name: dict[str, set[str]] = defaultdict(set)
    workspace_by_name: dict[str, set[str]] = defaultdict(set)
    for name, version in third_party:
        third_by_name[name].add(version)
    for name, version in workspace:
        workspace_by_name[name].add(version)

    errors: list[str] = []
    sbom_entries: dict[tuple[str, str], dict[str, object]] = {}
    for entry in entries:
        name = str(entry["name"])
        version = str(entry["version"])
        key = (name, version)
        if key in sbom_entries:
            errors.append(f"duplicate SPDX SBOM entry for {name} {version}")
            continue
        sbom_entries[key] = entry

    for name, version in sorted(release):
        versions = third_by_name.get(name, set())
        if not versions:
            if name in workspace_by_name:
                errors.append(
                    f"release component {name} {version} is a workspace package, "
                    "not a third-party Cargo.lock package"
                )
            else:
                errors.append(
                    f"release component {name} {version} is missing from Cargo.lock"
                )
        elif version not in versions:
            errors.append(
                f"release component {name} {version} does not match Cargo.lock "
                f"versions: {', '.join(sorted(versions))}"
            )

    sbom_by_name: dict[str, list[tuple[str, str]]] = defaultdict(list)
    for (name, version), entry in sbom_entries.items():
        sbom_by_name[name].append((version, str(entry["license"])))

    for (name, version), expected_license in sorted(release.items()):
        observed = sbom_by_name.get(name, [])
        if not observed:
            errors.append(
                f"release component {name} {version} is missing from the SPDX SBOM"
            )
            continue
        matches = [license for v, license in observed if v == version]
        if not matches:
            errors.append(
                f"release component {name} {version} does not match SPDX SBOM "
                f"versions: {', '.join(sorted(v for v, _ in observed))}"
            )
            continue
        observed_license = matches[0]
        if not sbom.has_declared_licence(observed_license):
            errors.append(
                f"release component {name} {version} has no declared licence in "
                f"the SPDX SBOM (licenseDeclared is {observed_license!r}); set it "
                "from the release inventory before the check"
            )
        elif sbom.normalize_license(observed_license) != sbom.normalize_license(
            expected_license
        ):
            errors.append(
                f"release component {name} {version} has SPDX declared licence "
                f"{observed_license!r}; expected {expected_license!r} from the "
                "release inventory"
            )

    for name, version in sorted(third_party):
        if (name, version) in release:
            continue
        if (name, version) in sbom_entries:
            continue
        sbom_versions = sorted(v for v, _ in sbom_by_name.get(name, []))
        if sbom_versions:
            errors.append(
                f"Cargo.lock package {name} {version} does not match SPDX SBOM "
                f"versions: {', '.join(sbom_versions)}"
            )
        else:
            errors.append(
                f"Cargo.lock package {name} {version} is missing from the SPDX SBOM"
            )

    for name, version in sorted(sbom_entries):
        key = (name, version)
        if key in third_party or key in workspace or key in release:
            continue
        if name in third_by_name:
            errors.append(
                f"SPDX SBOM entry {name} {version} does not match Cargo.lock "
                f"versions: {', '.join(sorted(third_by_name[name]))}"
            )
        elif name in workspace_by_name:
            errors.append(
                f"SPDX SBOM entry {name} {version} does not match Cargo.lock "
                f"workspace versions: {', '.join(sorted(workspace_by_name[name]))}"
            )
        else:
            errors.append(
                f"extra SPDX SBOM entry {name} {version} is not in Cargo.lock or "
                "the release inventory"
            )

    return errors, len(third_party), len(release), len(sbom_entries)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=(
            "Check full SPDX SBOM coverage against Cargo.lock and the release "
            "crate inventory."
        )
    )
    parser.add_argument(
        "cargo_lock",
        nargs="?",
        default=str(ROOT / "Cargo.lock"),
        help="path to Cargo.lock (default: Cargo.lock)",
    )
    parser.add_argument(
        "spdx_json",
        nargs="?",
        default=str(sbom.DEFAULT_SBOM),
        help="path to the SPDX JSON SBOM (default: dist/aethermail-linux-x86_64.spdx.json)",
    )
    parser.add_argument(
        "--inventory",
        default=str(DEFAULT_INVENTORY),
        help="path to release-crates.csv (default: the slice 3 packet inventory)",
    )
    args = parser.parse_args(argv)

    try:
        errors, lock_count, release_count, sbom_count = check(
            Path(args.cargo_lock),
            Path(args.inventory),
            Path(args.spdx_json),
        )
    except ValueError as error:
        print(f"SPDX SBOM check failed: {error}", file=sys.stderr)
        return 1

    if errors:
        for error in errors:
            print(f"error: {error}", file=sys.stderr)
        print("SPDX SBOM check failed.", file=sys.stderr)
        return 1

    print(
        f"SPDX SBOM check passed: {release_count} release components and "
        f"{lock_count} Cargo.lock third-party packages matched {sbom_count} "
        "SBOM entries by version and declared licence."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
