#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Validate an SPDX JSON SBOM against Cargo.lock and the release inventory.

The script checks that Syft recorded the SQLCipher and OpenSSL source crates
with the exact versions pinned in Cargo.lock. It also runs the full coverage
check: every Cargo package in the SBOM must match Cargo.lock, and every release
component and version in the release inventory must be present in both
Cargo.lock and the SBOM. It checks that the SBOM was made with the pinned Syft
version from the release commit. This script records no decision and approves
nothing.
"""

from __future__ import annotations

import argparse
import csv
import json
import re
import subprocess
import sys
import tomllib
from pathlib import Path
from urllib.parse import unquote

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_RELEASE_INVENTORY = (
    ROOT
    / "docs"
    / "superpowers"
    / "reviews"
    / "2026-12-15-slice-3-licence-notice-review"
    / "inventory"
    / "release-crates.csv"
)
REQUIRED_PACKAGES = ("sqlcipher-src", "openssl-src")
PINNED_SYFT_VERSION = "1.57.2"
PINNED_SYFT_TOOL = f"Tool: syft-{PINNED_SYFT_VERSION}"
SOURCE_NAME_PREFIX = "aethermail@"
COMMIT_RE = re.compile(r"[0-9a-f]{40}")


def fail(message: str) -> None:
    print(f"error: {message}", file=sys.stderr)
    raise SystemExit(1)


def normalize_commit(value: str) -> str:
    commit = value.strip().lower()
    if COMMIT_RE.fullmatch(commit) is None:
        raise ValueError(f"commit must be a full 40-character SHA: {value!r}")
    return commit


def current_head(root: Path = ROOT) -> str:
    try:
        result = subprocess.run(
            ["git", "rev-parse", "--verify", "HEAD"],
            cwd=root,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            check=False,
        )
    except OSError as error:
        raise ValueError(f"could not run git: {error}") from error
    if result.returncode != 0:
        raise ValueError("could not read the current HEAD commit")
    return normalize_commit(result.stdout)


def parse_cargo_purl(locator: str) -> tuple[str, str]:
    target = locator.split("#", 1)[0].split("?", 1)[0]
    body = target[len("pkg:cargo/") :]
    if "@" not in body:
        fail(f"SPDX cargo purl has no version: {locator}")
    name, version = body.split("@", 1)
    name = unquote(name)
    version = unquote(version)
    if not name or not version:
        fail(f"SPDX cargo purl is invalid: {locator}")
    return name, version


def load_lock(
    path: Path,
) -> tuple[set[tuple[str, str]], set[tuple[str, str]], dict[str, str]]:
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

    pairs: set[tuple[str, str]] = set()
    third_party: set[tuple[str, str]] = set()
    counts: dict[str, int] = {}
    for package in packages:
        if not isinstance(package, dict):
            fail("Cargo.lock contains an invalid package entry")
        name = package.get("name")
        version = package.get("version")
        if not isinstance(name, str) or not isinstance(version, str):
            fail("Cargo.lock contains a package without a string name and version")
        counts[name] = counts.get(name, 0) + 1
        key = (name, version)
        if key in pairs:
            fail(f"Cargo.lock has duplicate package {name} {version}")
        pairs.add(key)
        if "source" in package:
            third_party.add(key)

    versions: dict[str, str] = {}
    for name in REQUIRED_PACKAGES:
        if counts.get(name, 0) != 1:
            fail(
                f"Cargo.lock must contain exactly one {name} entry; "
                f"found {counts.get(name, 0)}"
            )
        versions[name] = next(
            version for package_name, version in pairs if package_name == name
        )

    return pairs, third_party, versions


def load_release_inventory(path: Path) -> set[tuple[str, str]]:
    try:
        with path.open("r", encoding="utf-8-sig", newline="") as handle:
            reader = csv.DictReader(handle)
            if reader.fieldnames is None or not {"package", "version"} <= set(
                reader.fieldnames
            ):
                fail(f"release inventory must have package and version columns: {path}")
            rows: set[tuple[str, str]] = set()
            for number, row in enumerate(reader, 2):
                name = row.get("package")
                version = row.get("version")
                if not name or not version:
                    fail(
                        f"release inventory row {number} is missing package or "
                        f"version: {path}"
                    )
                key = (name, version)
                if key in rows:
                    fail(f"release inventory has duplicate package {name} {version}: {path}")
                rows.add(key)
    except FileNotFoundError:
        fail(f"release inventory not found: {path}")
    except OSError as error:
        fail(f"could not read release inventory {path}: {error}")

    if not rows:
        fail(f"release inventory is empty: {path}")
    return rows


def check_syft_metadata(document: dict[str, object], path: Path, commit: str) -> None:
    creation = document.get("creationInfo")
    if not isinstance(creation, dict):
        fail(f"SPDX document has no creationInfo object: {path}")
    creators = creation.get("creators")
    if (
        not isinstance(creators, list)
        or not creators
        or not all(isinstance(creator, str) and creator for creator in creators)
    ):
        fail(f"SPDX creationInfo has no valid creators list: {path}")
    tools = [creator for creator in creators if creator.startswith("Tool: ")]
    if tools != [PINNED_SYFT_TOOL]:
        found = ", ".join(repr(tool) for tool in tools) if tools else "none"
        fail(
            f"SPDX SBOM must be made with pinned Syft v{PINNED_SYFT_VERSION}; "
            f"found tool creators: {found}"
        )
    name = document.get("name")
    expected_name = f"{SOURCE_NAME_PREFIX}{commit}"
    if name != expected_name:
        fail(
            f"SPDX SBOM source name is {name!r}; expected {expected_name!r} "
            f"for release commit {commit}"
        )


def spdx_packages(
    path: Path,
    commit: str,
) -> tuple[list[dict[str, object]], dict[str, list[str]]]:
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

    check_syft_metadata(document, path, commit)

    packages = document.get("packages")
    if not isinstance(packages, list):
        fail(f"SPDX document has no packages array: {path}")

    entries: list[dict[str, object]] = []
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

        refs = package.get("externalRefs", [])
        if not isinstance(refs, list):
            fail(f"SPDX entry for {name!r} has an invalid externalRefs field: {path}")
        cargo_identity: tuple[str, str] | None = None
        for ref in refs:
            if not isinstance(ref, dict):
                fail(f"SPDX entry for {name!r} has an invalid external reference: {path}")
            locator = ref.get("referenceLocator")
            if isinstance(locator, str) and locator.startswith("pkg:cargo/"):
                if cargo_identity is not None:
                    fail(f"SPDX entry for {name!r} has more than one cargo purl: {path}")
                cargo_identity = parse_cargo_purl(locator)
        entries.append({"name": name, "version": version, "cargo": cargo_identity})

    return entries, versions


def check_release_components(
    lock_pairs: set[tuple[str, str]],
    third_party: set[tuple[str, str]],
    inventory: set[tuple[str, str]],
    spdx_entries: list[dict[str, object]],
) -> None:
    for name, version in sorted(inventory):
        if (name, version) not in third_party:
            fail(
                f"release inventory entry {name} {version} is not a third-party "
                "package in Cargo.lock"
            )

    lock_names = {name for name, _ in lock_pairs}
    seen: dict[tuple[str, str], int] = {}
    for entry in spdx_entries:
        cargo = entry["cargo"]
        if isinstance(cargo, tuple):
            name, version = cargo
            version_info = entry["version"]
            if not isinstance(version_info, str) or not version_info:
                fail(f"SPDX entry for {name} has no versionInfo")
            if version_info != version:
                fail(
                    f"SPDX versionInfo for {name} is {version_info!r}; "
                    f"cargo purl version is {version!r}"
                )
            identity = (name, version)
        else:
            name = entry["name"]
            version = entry["version"]
            if not isinstance(name, str) or name not in lock_names:
                continue
            if not isinstance(version, str) or not version:
                fail(f"SPDX entry for {name} has no versionInfo")
            identity = (name, version)

        if identity not in lock_pairs:
            fail(
                f"SPDX SBOM has cargo package {identity[0]} {identity[1]} "
                "that is not in Cargo.lock"
            )
        seen[identity] = seen.get(identity, 0) + 1
        if seen[identity] > 1:
            fail(
                f"SPDX SBOM has {seen[identity]} entries for cargo package "
                f"{identity[0]} {identity[1]}; expected exactly one"
            )

    missing = sorted(inventory - set(seen))
    if missing:
        shown = ", ".join(f"{name} {version}" for name, version in missing[:20])
        extra = f" ... and {len(missing) - 20} more" if len(missing) > 20 else ""
        fail(f"SPDX SBOM is missing release components: {shown}{extra}")


def main() -> int:
    parser = argparse.ArgumentParser(
        description=(
            "Validate sqlcipher-src and openssl-src in an SPDX SBOM, and compare "
            "every release component and version with Cargo.lock and the "
            "release inventory."
        )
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
    parser.add_argument(
        "--release-inventory",
        default=str(DEFAULT_RELEASE_INVENTORY),
        help=(
            "path to the release crate inventory CSV "
            f"(default: {DEFAULT_RELEASE_INVENTORY.relative_to(ROOT).as_posix()})"
        ),
    )
    parser.add_argument(
        "--commit",
        default=None,
        help="full 40-character release commit SHA (default: current HEAD)",
    )
    args = parser.parse_args()

    try:
        commit = (
            normalize_commit(args.commit)
            if args.commit is not None
            else current_head()
        )
    except ValueError as error:
        fail(str(error))

    lock_path = Path(args.cargo_lock)
    spdx_path = Path(args.spdx_json)

    lock_pairs, third_party, expected = load_lock(lock_path)
    entries, observed = spdx_packages(spdx_path, commit)

    for name in REQUIRED_PACKAGES:
        entries_for_name = observed[name]
        if not entries_for_name:
            fail(f"SPDX file is missing the {name} package")
        if len(entries_for_name) != 1:
            fail(
                f"SPDX file has {len(entries_for_name)} entries for {name}; "
                "expected exactly one"
            )
        if entries_for_name[0] != expected[name]:
            fail(
                f"SPDX versionInfo for {name} is {entries_for_name[0]!r}; "
                f"expected {expected[name]!r} from Cargo.lock"
            )

    inventory = load_release_inventory(Path(args.release_inventory))
    check_release_components(lock_pairs, third_party, inventory, entries)

    print(
        f"SPDX SBOM check passed: syft={PINNED_SYFT_VERSION}, commit={commit}, "
        + ", ".join(
            f"{name}={observed[name][0]}" for name in REQUIRED_PACKAGES
        )
    )
    print(
        f"Full SPDX SBOM coverage check passed: {len(inventory)} release "
        "components and versions match Cargo.lock and the release inventory."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
