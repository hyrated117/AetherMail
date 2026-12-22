#!/usr/bin/env python3
"""Validate an SPDX JSON SBOM against the Rust lockfile.

The script checks that Syft recorded the SQLCipher and OpenSSL source crates
with the exact versions pinned in Cargo.lock.
"""

from __future__ import annotations

import argparse
import json
import sys
import tomllib
from pathlib import Path

REQUIRED_PACKAGES = ("sqlcipher-src", "openssl-src")


def fail(message: str) -> None:
    print(f"error: {message}", file=sys.stderr)
    raise SystemExit(1)


def lock_versions(path: Path) -> dict[str, str]:
    try:
        with path.open("rb") as handle:
            lock = tomllib.load(handle)
    except FileNotFoundError:
        fail(f"Cargo.lock not found: {path}")
    except (OSError, tomllib.TOMLDecodeError) as error:
        fail(f"could not read Cargo.lock {path}: {error}")

    packages = lock.get("package")
    if not isinstance(packages, list):
        fail(f"Cargo.lock has no package list: {path}")

    versions: dict[str, str] = {}
    counts: dict[str, int] = {}
    for package in packages:
        if not isinstance(package, dict):
            fail("Cargo.lock contains an invalid package entry")
        name = package.get("name")
        version = package.get("version")
        if not isinstance(name, str) or not isinstance(version, str):
            fail("Cargo.lock contains a package without a string name and version")
        counts[name] = counts.get(name, 0) + 1
        if name in REQUIRED_PACKAGES:
            versions[name] = version

    for name in REQUIRED_PACKAGES:
        if counts.get(name, 0) != 1:
            fail(
                f"Cargo.lock must contain exactly one {name} entry; "
                f"found {counts.get(name, 0)}"
            )

    return versions


def spdx_packages(path: Path) -> dict[str, list[str]]:
    try:
        with path.open("r", encoding="utf-8") as handle:
            text = handle.read()
    except FileNotFoundError:
        fail(f"SPDX file not found: {path}")
    except OSError as error:
        fail(f"could not read SPDX file {path}: {error}")

    if not text.strip():
        fail(f"SPDX file is empty: {path}")

    try:
        document = json.loads(text)
    except json.JSONDecodeError as error:
        fail(f"SPDX file is not valid JSON: {path}: {error}")

    if not isinstance(document, dict):
        fail(f"SPDX document is not a JSON object: {path}")

    packages = document.get("packages")
    if not isinstance(packages, list):
        fail(f"SPDX document has no packages array: {path}")

    versions: dict[str, list[str]] = {name: [] for name in REQUIRED_PACKAGES}
    for package in packages:
        if not isinstance(package, dict):
            fail(f"SPDX document contains an invalid package entry: {path}")
        name = package.get("name")
        version = package.get("versionInfo")
        if name in versions:
            if not isinstance(version, str) or not version:
                fail(f"SPDX entry for {name} has no versionInfo")
            versions[name].append(version)

    return versions


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Validate sqlcipher-src and openssl-src in an SPDX SBOM."
    )
    parser.add_argument(
        "cargo_lock",
        nargs="?",
        default="Cargo.lock",
        help="path to Cargo.lock (default: Cargo.lock)",
    )
    parser.add_argument(
        "spdx_json",
        nargs="?",
        default="dist/aethermail-linux-x86_64.spdx.json",
        help="path to the SPDX JSON file (default: dist/aethermail-linux-x86_64.spdx.json)",
    )
    args = parser.parse_args()

    lock_path = Path(args.cargo_lock)
    spdx_path = Path(args.spdx_json)

    expected = lock_versions(lock_path)
    observed = spdx_packages(spdx_path)

    for name in REQUIRED_PACKAGES:
        entries = observed[name]
        if not entries:
            fail(f"SPDX file is missing the {name} package")
        if len(entries) != 1:
            fail(
                f"SPDX file has {len(entries)} entries for {name}; expected exactly one"
            )
        if entries[0] != expected[name]:
            fail(
                f"SPDX versionInfo for {name} is {entries[0]!r}; "
                f"expected {expected[name]!r} from Cargo.lock"
            )

    print(
        "SPDX SBOM check passed: "
        + ", ".join(
            f"{name}={observed[name][0]}" for name in REQUIRED_PACKAGES
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
