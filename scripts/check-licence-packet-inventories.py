#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Regenerate and check licence-packet inventories from Cargo.lock.

The check compares the committed release and lockfile-only inventories and
licence files with data rebuilt from Cargo.lock, cargo tree and the cached
crate archives. It verifies each archive SHA-256 against Cargo.lock and copies
licence file bytes exactly. It also compares packages with no licence file
against the recorded list in known-missing-licence-files.json and fails on a
new gap or a stale record.

Run without arguments to check. Run with --write to replace the committed
inventories and licence files. This script records no decision and approves
nothing.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tomllib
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
LICENCE_DIR = BASE / "licence-files"
RELEASE_CSV = INVENTORY_DIR / "release-crates.csv"
RELEASE_MD = INVENTORY_DIR / "release-crates.md"
LOCKFILE_ONLY_CSV = INVENTORY_DIR / "lockfile-only-crates.csv"
LOCKFILE_ONLY_MD = INVENTORY_DIR / "lockfile-only-crates.md"
MISSING_LICENCE_RECORDS = INVENTORY_DIR / "known-missing-licence-files.json"
MISSING_LICENCE_SCHEMA = 1

RELEASE_PACKAGE = "aethermail-app"
TARGETS = {
    "linux": "x86_64-unknown-linux-gnu",
    "macos": "x86_64-apple-darwin",
    "windows": "x86_64-pc-windows-msvc",
}
BUNDLED_SOURCE_PACKAGES = ("sqlcipher-src", "openssl-src")
TREE_LINE_RE = re.compile(
    r"^([A-Za-z0-9_.+-]+) v([^ ]+)(?: \(\*\))?(?: \((proc-macro)\))?$"
)
EXCLUDE_SUFFIX = (
    ".a",
    ".c",
    ".h",
    ".pm",
    ".rs",
    ".go",
    ".py",
    ".sh",
    ".js",
    ".ts",
    ".css",
    ".html",
)


def run_cargo(*args: str) -> str:
    try:
        return subprocess.check_output(
            ["cargo", *args], cwd=ROOT, text=True, stderr=subprocess.PIPE
        )
    except FileNotFoundError as error:
        raise ValueError("cargo is not installed") from error
    except subprocess.CalledProcessError as error:
        detail = (error.stderr or "").strip()
        message = f"cargo {' '.join(args)} failed"
        if detail:
            message += f": {detail}"
        raise ValueError(message) from error


def load_lock_packages() -> dict[tuple[str, str], str]:
    try:
        with (ROOT / "Cargo.lock").open("rb") as handle:
            lock = tomllib.load(handle)
    except (OSError, tomllib.TOMLDecodeError) as error:
        raise ValueError(f"could not read Cargo.lock: {error}") from error

    raw = lock.get("package")
    if not isinstance(raw, list):
        raise ValueError("Cargo.lock has no package list")
    checksums: dict[tuple[str, str], str] = {}
    for entry in raw:
        if not isinstance(entry, dict) or "source" not in entry:
            continue
        name = entry.get("name")
        version = entry.get("version")
        source = entry.get("source")
        checksum = entry.get("checksum")
        if not all(isinstance(value, str) for value in (name, version, source, checksum)):
            raise ValueError("Cargo.lock has a third-party package with missing data")
        key = (name, version)
        if key in checksums:
            raise ValueError(f"Cargo.lock has duplicate package {name} {version}")
        checksums[key] = checksum
    if not checksums:
        raise ValueError("Cargo.lock has no third-party packages")
    return checksums


def tree_entries(edges: str, target: str) -> dict[tuple[str, str], bool]:
    output = run_cargo(
        "tree",
        "--locked",
        "-p",
        RELEASE_PACKAGE,
        "--edges",
        edges,
        "--target",
        target,
        "--prefix",
        "none",
    )
    entries: dict[tuple[str, str], bool] = {}
    for line in output.splitlines():
        match = TREE_LINE_RE.match(line.strip())
        if match:
            entries[(match.group(1), match.group(2))] = bool(match.group(3))
    return entries


def is_licence_file(relative_path: str) -> bool:
    path = Path(relative_path)
    parts = [part.lower() for part in path.parts]
    name = path.name.lower()
    if name.endswith(EXCLUDE_SUFFIX):
        return False
    if any(part in ("license", "licenses", "licence", "licences") for part in parts[:-1]):
        return True
    prefixes = (
        "license",
        "licence",
        "copying",
        "notice",
        "unlicense",
        "copyright",
        "thirdparty",
        "third-party",
    )
    return name.startswith(prefixes)


def archive_paths(archive_name: str) -> list[Path]:
    cargo_home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    return sorted((cargo_home / "registry" / "cache").glob(f"*/{archive_name}"))


def file_sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def ensure_archives(
    checksums: dict[tuple[str, str], str]
) -> dict[tuple[str, str], Path]:
    names = {
        key: f"{key[0]}-{key[1]}.crate" for key in checksums
    }
    missing = [
        key
        for key in checksums
        if not archive_paths(names[key])
    ]
    if missing:
        run_cargo("fetch", "--locked")

    result: dict[tuple[str, str], Path] = {}
    for key, expected in checksums.items():
        candidates = archive_paths(names[key])
        if not candidates:
            raise ValueError(
                f"missing cached archive for {key[0]} {key[1]}; run cargo fetch --locked"
            )
        for candidate in candidates:
            if file_sha256(candidate) == expected:
                result[key] = candidate
                break
        else:
            actual = file_sha256(candidates[0])
            raise ValueError(
                f"archive checksum mismatch for {names[key]}: "
                f"expected {expected}, got {actual}"
            )
    return result


def read_archive(
    archive: Path, expected_checksum: str
) -> tuple[str, dict[str, bytes]]:
    actual_checksum = file_sha256(archive)
    if actual_checksum != expected_checksum:
        raise ValueError(
            f"archive checksum mismatch for {archive.name}: "
            f"expected {expected_checksum}, got {actual_checksum}"
        )
    with tarfile.open(archive, "r:gz") as handle:
        members = [member for member in handle.getmembers() if member.isfile()]
        if not members:
            raise ValueError(f"{archive.name} has no files")
        root = members[0].name.split("/", 1)[0]
        try:
            manifest_file = handle.extractfile(f"{root}/Cargo.toml")
            if manifest_file is None:
                raise KeyError("Cargo.toml")
            manifest = tomllib.loads(manifest_file.read().decode("utf-8"))
        except (KeyError, tomllib.TOMLDecodeError, UnicodeDecodeError) as error:
            raise ValueError(f"could not read Cargo.toml in {archive.name}: {error}") from error
        package = manifest.get("package", {})
        declared = package.get("license") or package.get("license-file") or ""
        if not isinstance(declared, str):
            raise ValueError(f"invalid declared licence in {archive.name}")
        license_file = package.get("license-file")
        if license_file is not None and not isinstance(license_file, str):
            raise ValueError(f"invalid license-file in {archive.name}")

        files: dict[str, bytes] = {}
        for member in members:
            relative = member.name[len(root) + 1 :]
            if not relative or relative.startswith("/") or ".." in Path(relative).parts:
                raise ValueError(f"unsafe path {relative!r} in {archive.name}")
            if not is_licence_file(relative) and relative != license_file:
                continue
            source = handle.extractfile(member)
            if source is None:
                continue
            files[relative] = source.read()
        if license_file and license_file not in files:
            raise ValueError(
                f"declared license-file {license_file!r} is missing from {archive.name}"
            )
    return declared, files


def build_rows() -> tuple[list[dict[str, object]], dict[Path, bytes]]:
    checksums = load_lock_packages()
    target_entries = {
        short: tree_entries("normal", triple)
        for short, triple in TARGETS.items()
    }
    normal_keys = set().union(*target_entries.values())
    release_keys = {key for key in normal_keys if key in checksums}

    build_keys: set[tuple[str, str]] = set()
    for triple in TARGETS.values():
        build_keys.update(
            key for key in tree_entries("normal,build", triple) if key in checksums
        )
    release_keys.update(
        key for key in build_keys if key[0] in BUNDLED_SOURCE_PACKAGES
    )

    proc_macro_keys = {
        key
        for entries in target_entries.values()
        for key, proc_macro in entries.items()
        if proc_macro
    }
    archives = ensure_archives(checksums)
    rows: list[dict[str, object]] = []
    licence_entries: dict[Path, bytes] = {}
    for key in sorted(checksums):
        name, version = key
        is_release = key in release_keys
        sub = "release" if is_release else "lockfile-only"
        declared, archive_files = read_archive(archives[key], checksums[key])
        crate = f"{name}-{version}"
        licence_files = []
        for relative, content in sorted(archive_files.items()):
            packet_path = f"licence-files/{sub}/{crate}/{relative}"
            licence_files.append(packet_path)
            licence_entries[BASE / packet_path] = content
        if is_release:
            targets = [
                short for short in TARGETS if key in target_entries[short]
            ] or list(TARGETS)
            if key in proc_macro_keys:
                role = "proc-macro"
            elif name in BUNDLED_SOURCE_PACKAGES and key not in normal_keys:
                role = "bundled source"
            else:
                role = "normal"
            row = {
                "package": name,
                "version": version,
                "targets": ";".join(targets),
                "role": role,
                "declared_license": declared,
                "license_files": ";".join(licence_files),
                "archive": archives[key].name,
                "archive_sha256": checksums[key],
                "is_release": True,
            }
        else:
            role = (
                "sqlite-wasm-rs dependency; not in x86 release graph"
                if name == "rsqlite-vfs"
                else "lockfile-only; not in x86 release graph"
            )
            row = {
                "package": name,
                "version": version,
                "role": role,
                "declared_license": declared,
                "license_files": ";".join(licence_files),
                "archive": archives[key].name,
                "archive_sha256": checksums[key],
                "is_release": False,
            }
        rows.append(row)
    return rows, licence_entries


def render_csv(rows: list[dict[str, object]], *, release: bool) -> bytes:
    if release:
        fields = [
            "package",
            "version",
            "targets",
            "role",
            "declared_license",
            "license_files",
            "archive",
            "archive_sha256",
        ]
    else:
        fields = [
            "package",
            "version",
            "role",
            "declared_license",
            "license_files",
            "archive",
            "archive_sha256",
        ]
    buffer = io.StringIO(newline="")
    writer = csv.DictWriter(
        buffer, fieldnames=fields, extrasaction="ignore", lineterminator="\r\n"
    )
    writer.writeheader()
    writer.writerows(rows)
    return buffer.getvalue().encode("utf-8")


def render_markdown(rows: list[dict[str, object]], *, release: bool) -> bytes:
    title = "Release crate license inventory" if release else "Lockfile-only additions"
    lines = [
        f"# {title}",
        "",
        f"Rows: {len(rows)}.",
        "",
        "| Package | Version | Role / targets | Declared license | Exact license files |",
        "| --- | --- | --- | --- | --- |",
    ]
    for row in rows:
        files = row["license_files"]
        cell = (
            "<br>".join(f"`{path}`" for path in str(files).split(";"))
            if files
            else "**NONE IN CRATE**"
        )
        middle = (
            f"{row['targets']} / {row['role']}" if release else str(row["role"])
        )
        lines.append(
            f"| {row['package']} | {row['version']} | {middle} | "
            f"{row['declared_license']} | {cell} |"
        )
    return ("\n".join(lines) + "\n").encode("utf-8")


def display_path(path: Path) -> str:
    try:
        return path.relative_to(ROOT).as_posix()
    except ValueError:
        return str(path)


def load_missing_licence_records(
    path: Path = MISSING_LICENCE_RECORDS,
) -> set[tuple[str, str]]:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except OSError as error:
        raise ValueError(f"could not read {display_path(path)}: {error}") from error
    except json.JSONDecodeError as error:
        raise ValueError(f"could not parse {display_path(path)}: {error}") from error
    if not isinstance(data, dict):
        raise ValueError(f"{display_path(path)} must contain a JSON object")
    expected = {"schema", "note", "packages"}
    if set(data) != expected:
        raise ValueError(
            f"{display_path(path)} must have exactly these keys: "
            + ", ".join(sorted(expected))
        )
    if type(data["schema"]) is not int or data["schema"] != MISSING_LICENCE_SCHEMA:
        raise ValueError(
            f"{display_path(path)} schema must be {MISSING_LICENCE_SCHEMA}"
        )
    if not isinstance(data["note"], str) or not data["note"]:
        raise ValueError(f"{display_path(path)} note must be a non-empty string")
    entries = data["packages"]
    if not isinstance(entries, list):
        raise ValueError(f"{display_path(path)} packages must be a list")
    records: set[tuple[str, str]] = set()
    for entry in entries:
        if not isinstance(entry, dict) or set(entry) != {"package", "version"}:
            raise ValueError(
                f"{display_path(path)} package entries need only package and version"
            )
        package = entry.get("package")
        version = entry.get("version")
        if not isinstance(package, str) or not package:
            raise ValueError(f"{display_path(path)} has a package with no name")
        if not isinstance(version, str) or not version:
            raise ValueError(f"{display_path(path)} has a package with no version")
        key = (package, version)
        if key in records:
            raise ValueError(
                f"{display_path(path)} has duplicate package {package} {version}"
            )
        records.add(key)
    return records


def check_missing_licence_records(
    rows: list[dict[str, object]],
    recorded: set[tuple[str, str]],
    path: Path = MISSING_LICENCE_RECORDS,
) -> None:
    current = {
        (str(row["package"]), str(row["version"]))
        for row in rows
        if not row["license_files"]
    }
    new = sorted(current - recorded)
    stale = sorted(recorded - current)
    if not new and not stale:
        return
    parts: list[str] = []
    if new:
        parts.append(
            "new packages with no licence file: "
            + ", ".join(f"{name} {version}" for name, version in new)
        )
    if stale:
        parts.append(
            "recorded packages that now have a licence file or are absent from "
            "Cargo.lock: "
            + ", ".join(f"{name} {version}" for name, version in stale)
        )
    raise ValueError(
        "; ".join(parts)
        + f". Update {display_path(path)} only after review; this check approves nothing"
    )


def expected_packet(
    rows: list[dict[str, object]], licence_entries: dict[Path, bytes]
) -> tuple[dict[Path, bytes], dict[Path, bytes]]:
    release = [row for row in rows if row["is_release"]]
    lock_only = [row for row in rows if not row["is_release"]]
    inventories = {
        RELEASE_CSV: render_csv(release, release=True),
        RELEASE_MD: render_markdown(release, release=True),
        LOCKFILE_ONLY_CSV: render_csv(lock_only, release=False),
        LOCKFILE_ONLY_MD: render_markdown(lock_only, release=False),
    }
    return inventories, licence_entries


def check_packet(
    inventories: dict[Path, bytes], files: dict[Path, bytes]
) -> list[str]:
    errors: list[str] = []
    for path, expected in inventories.items():
        if not path.is_file():
            errors.append(f"{path.relative_to(ROOT)}: file is missing")
        elif path.read_bytes() != expected:
            errors.append(
                f"{path.relative_to(ROOT)}: does not match regenerated data"
            )

    actual_files = {
        path: path.read_bytes()
        for path in LICENCE_DIR.rglob("*")
        if path.is_file()
    }
    for path, expected in files.items():
        if path not in actual_files:
            errors.append(f"{path.relative_to(ROOT)}: licence file is missing")
        elif actual_files[path] != expected:
            errors.append(
                f"{path.relative_to(ROOT)}: licence file content differs"
            )
    for path in sorted(actual_files):
        if path not in files:
            errors.append(f"{path.relative_to(ROOT)}: unexpected licence file")
    return errors


def write_packet(
    inventories: dict[Path, bytes], files: dict[Path, bytes]
) -> None:
    for path, content in inventories.items():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(content)

    temporary = BASE / ".licence-files.tmp"
    if temporary.exists():
        shutil.rmtree(temporary)
    for path, content in files.items():
        relative = path.relative_to(LICENCE_DIR)
        out = temporary / relative
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_bytes(content)
    if LICENCE_DIR.exists():
        shutil.rmtree(LICENCE_DIR)
    temporary.rename(LICENCE_DIR)


def main() -> int:
    parser = argparse.ArgumentParser(
        description=(
            "Check or regenerate the slice 3 licence packet inventories and "
            "licence files from Cargo.lock."
        )
    )
    parser.add_argument(
        "--write",
        action="store_true",
        help="replace the committed inventories and licence files",
    )
    args = parser.parse_args()

    try:
        rows, licence_entries = build_rows()
        recorded = load_missing_licence_records()
        check_missing_licence_records(rows, recorded)
        inventories, files = expected_packet(rows, licence_entries)
    except (OSError, ValueError) as error:
        print(f"Licence packet inventory check failed: {error}", file=sys.stderr)
        return 1

    release_count = sum(1 for row in rows if row["is_release"])
    counts = (
        f"{len(rows)} packages ({release_count} release, "
        f"{len(rows) - release_count} lockfile-only), "
        f"{len(inventories)} inventory files and {len(files)} licence files"
    )
    if args.write:
        try:
            write_packet(inventories, files)
        except OSError as error:
            print(f"Licence packet inventory write failed: {error}", file=sys.stderr)
            return 1
        print(f"Wrote {counts} from Cargo.lock and the cached crate archives.")
        return 0

    errors = check_packet(inventories, files)
    if errors:
        for error in errors[:50]:
            print(error, file=sys.stderr)
        if len(errors) > 50:
            print(f"... and {len(errors) - 50} more", file=sys.stderr)
        print(
            "Licence packet inventory check failed: committed inventories or "
            "licence files do not match Cargo.lock and the crate archives.",
            file=sys.stderr,
        )
        return 1
    print(f"Checked {counts} against Cargo.lock and the cached crate archives.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
