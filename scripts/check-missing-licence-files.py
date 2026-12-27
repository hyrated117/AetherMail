#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Fail closed when a package has no licence file and is not in the baseline.

The check reads the slice 3 licence-packet inventories. It records the known
packages that have no licence file in the inventory baseline. It fails when a
package with no licence file is not in that baseline, and when a baseline
entry now has a licence file. It records no approval and changes no gate
decision.
"""

from __future__ import annotations

import csv
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BASE = (
    ROOT
    / "docs"
    / "superpowers"
    / "reviews"
    / "2026-12-15-slice-3-licence-notice-review"
)
INVENTORY_DIR = BASE / "inventory"
INVENTORIES = (
    ("release", INVENTORY_DIR / "release-crates.csv"),
    ("lockfile-only", INVENTORY_DIR / "lockfile-only-crates.csv"),
)
BASELINE = INVENTORY_DIR / "missing-licence-file-baseline.json"
REQUIRED_COLUMNS = ("package", "version", "license_files")
MISSING_MARKERS = {"", "none", "none in crate"}


def display(path: Path) -> str:
    try:
        return str(path.relative_to(ROOT))
    except ValueError:
        return str(path)


def has_no_licence_file(value: str) -> bool:
    return value.strip().lower() in MISSING_MARKERS


def load_inventory(scope: str, path: Path) -> list[tuple[str, str, bool]]:
    try:
        with path.open(newline="", encoding="utf-8-sig") as handle:
            reader = csv.DictReader(handle)
            fields = set(reader.fieldnames or ())
            missing_columns = [
                column for column in REQUIRED_COLUMNS if column not in fields
            ]
            if missing_columns:
                raise ValueError(
                    f"{display(path)} is missing column(s): "
                    + ", ".join(missing_columns)
                )
            rows: list[tuple[str, str, bool]] = []
            for line, row in enumerate(reader, start=2):
                package = (row.get("package") or "").strip()
                version = (row.get("version") or "").strip()
                if not package or not version:
                    raise ValueError(
                        f"{display(path)} line {line} has no package or version"
                    )
                files = row.get("license_files") or ""
                rows.append((package, version, has_no_licence_file(files)))
    except OSError as error:
        raise ValueError(f"could not read {display(path)}: {error}") from error
    return rows


def load_baseline(path: Path) -> set[tuple[str, str]]:
    try:
        with path.open(encoding="utf-8") as handle:
            data = json.load(handle)
    except OSError as error:
        raise ValueError(f"could not read {display(path)}: {error}") from error
    except json.JSONDecodeError as error:
        raise ValueError(f"could not parse {display(path)}: {error}") from error
    if not isinstance(data, dict) or not isinstance(data.get("packages"), list):
        raise ValueError(f"{display(path)} must have a packages list")

    keys: set[tuple[str, str]] = set()
    for index, entry in enumerate(data["packages"]):
        if not isinstance(entry, dict):
            raise ValueError(f"{display(path)} entry {index} is not an object")
        package = entry.get("package")
        version = entry.get("version")
        if (
            not isinstance(package, str)
            or not package.strip()
            or not isinstance(version, str)
            or not version.strip()
        ):
            raise ValueError(
                f"{display(path)} entry {index} needs a package and version"
            )
        key = (package.strip(), version.strip())
        if key in keys:
            raise ValueError(
                f"{display(path)} has duplicate package {key[0]} {key[1]}"
            )
        keys.add(key)
    return keys


def check(
    inventories: tuple[tuple[str, Path], ...] | None = None,
    baseline_path: Path | None = None,
) -> tuple[list[str], int, int, int]:
    if inventories is None:
        inventories = INVENTORIES
    if baseline_path is None:
        baseline_path = BASELINE

    baseline = load_baseline(baseline_path)
    rows: dict[tuple[str, str], tuple[str, bool]] = {}
    for scope, path in inventories:
        for package, version, missing in load_inventory(scope, path):
            key = (package, version)
            if key in rows:
                raise ValueError(f"duplicate inventory package {package} {version}")
            rows[key] = (scope, missing)

    errors: list[str] = []
    for key in sorted(rows):
        scope, missing = rows[key]
        if missing and key not in baseline:
            errors.append(
                f"{scope}: {key[0]} {key[1]} has no licence file and is not "
                f"in {display(baseline_path)}"
            )
    for key in sorted(baseline):
        row = rows.get(key)
        if row is not None and not row[1]:
            errors.append(
                f"{row[0]}: baseline entry {key[0]} {key[1]} now has a "
                "licence file; remove it from the baseline after review"
            )

    missing_total = sum(1 for _, missing in rows.values() if missing)
    return errors, len(rows), missing_total, len(baseline)


def main() -> int:
    try:
        errors, total, missing, baseline_entries = check()
    except ValueError as error:
        print(f"Missing licence file check failed: {error}", file=sys.stderr)
        return 1

    if errors:
        for error in errors:
            print(f"error: {error}", file=sys.stderr)
        print("Missing licence file check failed.", file=sys.stderr)
        return 1

    print(
        f"Missing licence file check passed: {total} inventory packages, "
        f"{missing} with no licence file, all recorded in the baseline "
        f"({baseline_entries} entries)."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
