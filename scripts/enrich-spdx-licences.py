#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Add declared licences from the release inventory to a Syft SPDX SBOM.

Syft records licenseDeclared as NOASSERTION for Cargo crates. This step sets
licenseDeclared for each Cargo package whose name and version are in the
release inventory. It keeps a matching declared licence, fills an empty,
NONE or NOASSERTION value, and fails on a different declared licence. It
records no approval and changes no gate decision.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True

import spdx_sbom as sbom

DEFAULT_INVENTORY = sbom.DEFAULT_INVENTORY


def enrich(
    spdx_json: Path, inventory: Path | None = None
) -> tuple[int, int]:
    if inventory is None:
        inventory = DEFAULT_INVENTORY
    document = sbom.load_document(spdx_json)
    release = sbom.load_release_inventory(inventory)
    entries = sbom.cargo_packages(document, spdx_json)

    updated = 0
    matched = 0
    for entry in entries:
        name = str(entry["name"])
        version = str(entry["version"])
        expected = release.get((name, version))
        if expected is None:
            continue
        license_declared = str(entry["license"])
        if sbom.has_declared_licence(license_declared):
            if sbom.normalize_license(license_declared) != sbom.normalize_license(
                expected
            ):
                raise ValueError(
                    f"SPDX declared licence for {name} {version} is "
                    f"{license_declared!r}, which conflicts with {expected!r} "
                    "from the release inventory"
                )
            matched += 1
            continue
        package = entry["package"]
        assert isinstance(package, dict)
        package["licenseDeclared"] = expected
        updated += 1

    payload = json.dumps(document, indent=2, ensure_ascii=False) + "\n"
    directory = spdx_json.parent
    with tempfile.NamedTemporaryFile(
        "w", encoding="utf-8", dir=directory, delete=False
    ) as handle:
        handle.write(payload)
        temporary = Path(handle.name)
    try:
        os.replace(temporary, spdx_json)
    except OSError:
        temporary.unlink(missing_ok=True)
        raise
    return updated, matched


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=(
            "Add declared licences from the release inventory to a Syft SPDX "
            "JSON SBOM."
        )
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
        updated, matched = enrich(Path(args.spdx_json), Path(args.inventory))
    except (OSError, ValueError) as error:
        print(f"SPDX licence update failed: {error}", file=sys.stderr)
        return 1

    print(
        f"SPDX licence update passed: set declared licence on {updated} "
        f"package(s); {matched} already matched the release inventory."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
