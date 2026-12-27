#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Shared helpers for the SPDX SBOM licence and coverage scripts.

The helpers read Cargo.lock, the release inventory CSV and real Syft SPDX
JSON output. Syft records Cargo crates from Cargo.lock. Sourced crates get a
pkg:cargo purl. Workspace packages have no purl. Syft also adds a document
root package and non-Cargo packages, for example GitHub Actions references.
"""

from __future__ import annotations

import csv
import json
import tomllib
import urllib.parse
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_INVENTORY = (
    ROOT
    / "docs"
    / "superpowers"
    / "reviews"
    / "2026-12-15-slice-3-licence-notice-review"
    / "inventory"
    / "release-crates.csv"
)
DEFAULT_SBOM = ROOT / "dist" / "aethermail-linux-x86_64.spdx.json"
INVENTORY_COLUMNS = ("package", "version", "declared_license")
MISSING_LICENCES = {"", "none", "noassertion"}


def display(path: Path) -> str:
    try:
        return str(path.relative_to(ROOT))
    except ValueError:
        return str(path)


def normalize_license(value: str) -> str:
    return " ".join(value.split())


def has_declared_licence(value: str) -> bool:
    return normalize_license(value).lower() not in MISSING_LICENCES


def load_lock(path: Path) -> tuple[set[tuple[str, str]], set[tuple[str, str]]]:
    try:
        with path.open("rb") as handle:
            lock = tomllib.load(handle)
    except OSError as error:
        raise ValueError(f"could not read {display(path)}: {error}") from error
    except tomllib.TOMLDecodeError as error:
        raise ValueError(f"could not parse {display(path)}: {error}") from error

    packages = lock.get("package")
    if not isinstance(packages, list):
        raise ValueError(f"{display(path)} has no package list")

    third_party: set[tuple[str, str]] = set()
    workspace: set[tuple[str, str]] = set()
    for index, package in enumerate(packages):
        if not isinstance(package, dict):
            raise ValueError(f"{display(path)} entry {index} is not a table")
        name = package.get("name")
        version = package.get("version")
        if not isinstance(name, str) or not name.strip():
            raise ValueError(f"{display(path)} entry {index} has no name")
        if not isinstance(version, str) or not version.strip():
            raise ValueError(f"{display(path)} entry {index} has no version")
        key = (name.strip(), version.strip())
        if key in third_party or key in workspace:
            raise ValueError(f"{display(path)} has duplicate package {key[0]} {key[1]}")
        source = package.get("source")
        if source is None:
            workspace.add(key)
        elif not isinstance(source, str) or not source.strip():
            raise ValueError(
                f"{display(path)} package {key[0]} {key[1]} has an empty source"
            )
        else:
            third_party.add(key)
    return third_party, workspace


def load_release_inventory(path: Path) -> dict[tuple[str, str], str]:
    try:
        with path.open(newline="", encoding="utf-8-sig") as handle:
            reader = csv.DictReader(handle)
            fields = set(reader.fieldnames or ())
            missing_columns = [
                column for column in INVENTORY_COLUMNS if column not in fields
            ]
            if missing_columns:
                raise ValueError(
                    f"{display(path)} is missing column(s): "
                    + ", ".join(missing_columns)
                )
            rows: dict[tuple[str, str], str] = {}
            for line, row in enumerate(reader, start=2):
                package = (row.get("package") or "").strip()
                version = (row.get("version") or "").strip()
                declared_license = (row.get("declared_license") or "").strip()
                if not package or not version:
                    raise ValueError(
                        f"{display(path)} line {line} has no package or version"
                    )
                if not declared_license:
                    raise ValueError(
                        f"{display(path)} line {line} has no declared_license"
                    )
                key = (package, version)
                if key in rows:
                    raise ValueError(
                        f"{display(path)} has duplicate package {package} {version}"
                    )
                rows[key] = declared_license
    except OSError as error:
        raise ValueError(f"could not read {display(path)}: {error}") from error
    if not rows:
        raise ValueError(f"{display(path)} has no release components")
    return rows


def parse_cargo_purl(locator: str) -> tuple[str, str] | None:
    if not locator.startswith("pkg:cargo/"):
        return None
    rest = locator[len("pkg:cargo/") :].split("#", 1)[0].split("?", 1)[0]
    if "@" not in rest:
        raise ValueError(f"Cargo purl {locator!r} has no version")
    raw_name, raw_version = rest.split("@", 1)
    name = urllib.parse.unquote(raw_name)
    version = urllib.parse.unquote(raw_version)
    if not name or not version or "/" in name:
        raise ValueError(f"Cargo purl {locator!r} is not valid")
    return name, version


def load_document(path: Path) -> dict:
    try:
        with path.open(encoding="utf-8") as handle:
            document = json.load(handle)
    except OSError as error:
        raise ValueError(f"could not read {display(path)}: {error}") from error
    except json.JSONDecodeError as error:
        raise ValueError(f"could not parse {display(path)}: {error}") from error

    if not isinstance(document, dict):
        raise ValueError(f"{display(path)} is not a JSON object")
    spdx_version = document.get("spdxVersion")
    if not isinstance(spdx_version, str) or not spdx_version.startswith("SPDX-"):
        raise ValueError(f"{display(path)} has no SPDX version")
    if not isinstance(document.get("packages"), list):
        raise ValueError(f"{display(path)} has no packages list")
    return document


def cargo_packages(document: dict, path: Path) -> list[dict[str, object]]:
    """Return Cargo crate packages from a Syft SPDX JSON document.

    The Syft document root package and packages from other ecosystems are
    ignored. Workspace packages from Cargo.lock have no Cargo purl and are
    kept as crate packages.
    """
    entries: list[dict[str, object]] = []
    for index, package in enumerate(document["packages"]):
        if not isinstance(package, dict):
            raise ValueError(f"{display(path)} package {index} is not an object")
        spdx_id = package.get("SPDXID")
        if isinstance(spdx_id, str) and spdx_id.startswith("SPDXRef-DocumentRoot-"):
            continue

        refs = package.get("externalRefs", [])
        if not isinstance(refs, list):
            raise ValueError(
                f"{display(path)} package {index} has an invalid externalRefs"
            )
        cargo_match: tuple[str, str] | None = None
        non_cargo_purl = False
        for ref in refs:
            if not isinstance(ref, dict):
                raise ValueError(
                    f"{display(path)} package {index} has an invalid externalRef"
                )
            if ref.get("referenceType") != "purl":
                continue
            locator = ref.get("referenceLocator")
            if not isinstance(locator, str) or not locator.startswith("pkg:"):
                raise ValueError(
                    f"{display(path)} package {index} has an invalid purl"
                )
            parsed = parse_cargo_purl(locator)
            if parsed is None:
                non_cargo_purl = True
                continue
            if cargo_match is not None and cargo_match != parsed:
                raise ValueError(
                    f"{display(path)} package {index} has conflicting Cargo purls"
                )
            cargo_match = parsed

        if cargo_match is None and non_cargo_purl:
            continue

        name = package.get("name")
        version = package.get("versionInfo")
        if not isinstance(name, str) or not name.strip():
            raise ValueError(f"{display(path)} package {index} has no name")
        if not isinstance(version, str) or not version.strip():
            raise ValueError(
                f"{display(path)} package {index} has no versionInfo"
            )
        name = name.strip()
        version = version.strip()
        if cargo_match is not None and cargo_match != (name, version):
            raise ValueError(
                f"{display(path)} package {name} {version} does not match "
                f"its Cargo purl for {cargo_match[0]} {cargo_match[1]}"
            )
        license_declared = package.get("licenseDeclared", "")
        if license_declared is None:
            license_declared = ""
        if not isinstance(license_declared, str):
            raise ValueError(
                f"{display(path)} package {index} has an invalid licenseDeclared"
            )
        entries.append(
            {
                "package": package,
                "name": name,
                "version": version,
                "license": license_declared,
            }
        )
    return entries
