#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Generate and check licence-packet inventories from Cargo.lock.

The slice 3 licence packet inventories are refreshed from Cargo.lock. This
script writes two clearly marked machine-generated files beside the packet
inventories and fails when they no longer match Cargo.lock or the packet
inventory coverage:

- cargo-lock-crates.generated.csv: all third-party packages in Cargo.lock.
- notice-candidates.generated.md: review candidates whose name and version are
  absent from the release and lockfile-only packet inventories, plus packet
  rows whose name and version are absent from Cargo.lock.

The check also verifies that each Markdown inventory matches its CSV inventory.
It pins the current drift in inventory/known-drift-baseline.json so new
Cargo.lock or packet drift fails even after --write. The refreshed packet has
zero missing and zero stale rows. Run without arguments to check. Run with
--write to regenerate snapshots only when the drift matches the pinned
baseline. Run with --pin-baseline to record a refreshed baseline after review.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import io
import json
import re
import sys
import tomllib
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LOCK_PATH = ROOT / "Cargo.lock"
INVENTORY_DIR = (
    ROOT
    / "docs"
    / "superpowers"
    / "reviews"
    / "2026-12-15-slice-3-licence-notice-review"
    / "inventory"
)
RELEASE_CSV = INVENTORY_DIR / "release-crates.csv"
LOCKFILE_ONLY_CSV = INVENTORY_DIR / "lockfile-only-crates.csv"
RELEASE_MD = INVENTORY_DIR / "release-crates.md"
LOCKFILE_ONLY_MD = INVENTORY_DIR / "lockfile-only-crates.md"
PACKAGES_CSV = INVENTORY_DIR / "cargo-lock-crates.generated.csv"
ROW_COUNT_RE = re.compile(r"^Rows:\s*([0-9]+)\.\s*$")
CANDIDATES_MD = INVENTORY_DIR / "notice-candidates.generated.md"
BASELINE_PATH = INVENTORY_DIR / "known-drift-baseline.json"
BASELINE_SCHEMA = 1
WRITE_COMMAND = "python3 scripts/check-licence-packet.py --write"
PIN_COMMAND = "python3 scripts/check-licence-packet.py --pin-baseline"
GENERATED_NOTICE = (
    "Machine-generated from Cargo.lock. Do not edit by hand. "
    f"Run `{WRITE_COMMAND}`."
)


@dataclass(frozen=True)
class Package:
    name: str
    version: str
    source: str
    checksum: str


def relative(path: Path) -> str:
    return path.relative_to(ROOT).as_posix()


def load_lock_packages() -> list[Package]:
    try:
        with LOCK_PATH.open("rb") as handle:
            lock = tomllib.load(handle)
    except FileNotFoundError as error:
        raise ValueError(f"Cargo.lock not found: {relative(LOCK_PATH)}") from error
    except (OSError, tomllib.TOMLDecodeError) as error:
        raise ValueError(f"could not read {relative(LOCK_PATH)}: {error}") from error

    raw_packages = lock.get("package")
    if not isinstance(raw_packages, list):
        raise ValueError(f"{relative(LOCK_PATH)} has no package list")

    packages: list[Package] = []
    for entry in raw_packages:
        if not isinstance(entry, dict):
            raise ValueError(f"{relative(LOCK_PATH)} contains an invalid package entry")
        name = entry.get("name")
        version = entry.get("version")
        if not isinstance(name, str) or not isinstance(version, str):
            raise ValueError(
                f"{relative(LOCK_PATH)} contains a package without a string name and version"
            )
        if "source" not in entry:
            continue
        source = entry.get("source")
        checksum = entry.get("checksum", "")
        if not isinstance(source, str) or not isinstance(checksum, str):
            raise ValueError(
                f"{relative(LOCK_PATH)} has an invalid source or checksum for {name} {version}"
            )
        packages.append(
            Package(name=name, version=version, source=source, checksum=checksum)
        )

    packages.sort(key=lambda package: (package.name, package.version, package.source))
    if not packages:
        raise ValueError(f"{relative(LOCK_PATH)} has no third-party packages")
    return packages


def load_inventory_rows(path: Path) -> list[tuple[str, str]]:
    try:
        with path.open("r", encoding="utf-8-sig", newline="") as handle:
            reader = csv.DictReader(handle)
            if reader.fieldnames is None or not {"package", "version"} <= set(
                reader.fieldnames
            ):
                raise ValueError(f"{relative(path)} must have package and version columns")
            rows: list[tuple[str, str]] = []
            for number, row in enumerate(reader, 2):
                name = row.get("package")
                version = row.get("version")
                if not name or not version:
                    raise ValueError(
                        f"{relative(path)} row {number} is missing package or version"
                    )
                rows.append((name, version))
    except FileNotFoundError as error:
        raise ValueError(f"packet inventory not found: {relative(path)}") from error
    except OSError as error:
        raise ValueError(f"could not read {relative(path)}: {error}") from error
    return rows


def load_markdown_inventory_rows(path: Path) -> list[tuple[str, str]]:
    try:
        text = path.read_text(encoding="utf-8-sig")
    except FileNotFoundError as error:
        raise ValueError(f"packet inventory not found: {relative(path)}") from error
    except (OSError, UnicodeDecodeError) as error:
        raise ValueError(f"could not read {relative(path)}: {error}") from error

    declared: int | None = None
    rows: list[tuple[str, str]] = []
    for line in text.splitlines():
        stripped = line.strip()
        count_match = ROW_COUNT_RE.match(stripped)
        if count_match:
            if declared is not None:
                raise ValueError(f"{relative(path)} has more than one Rows line")
            declared = int(count_match.group(1))
            continue
        if not stripped.startswith("|"):
            continue
        cells = [cell.strip() for cell in stripped.strip("|").split("|")]
        if len(cells) < 2:
            raise ValueError(f"{relative(path)} has an invalid table row")
        if cells[0] == "Package" or set(cells[0]) <= {"-", ":", " "}:
            continue
        name, version = cells[0], cells[1]
        if not name or not version:
            raise ValueError(f"{relative(path)} has a row with no package or version")
        rows.append((name, version))

    if declared is None:
        raise ValueError(f"{relative(path)} has no Rows line")
    if declared != len(rows):
        raise ValueError(
            f"{relative(path)} declares {declared} rows but contains {len(rows)}"
        )
    return rows


def load_packet_coverage() -> tuple[
    list[tuple[str, str, str]], dict[tuple[str, str], list[str]]
]:
    rows: list[tuple[str, str, str]] = []
    sources: dict[tuple[str, str], list[str]] = {}
    for csv_path, md_path in (
        (RELEASE_CSV, RELEASE_MD),
        (LOCKFILE_ONLY_CSV, LOCKFILE_ONLY_MD),
    ):
        csv_rows = load_inventory_rows(csv_path)
        md_rows = load_markdown_inventory_rows(md_path)
        if md_rows != csv_rows:
            raise ValueError(
                f"{relative(md_path)} rows do not match {relative(csv_path)}"
            )
        for name, version in csv_rows:
            key = (name, version)
            rows.append((name, version, csv_path.name))
            sources.setdefault(key, []).append(csv_path.name)
    return rows, sources


def fingerprint_json(value: object) -> str:
    payload = (
        json.dumps(value, ensure_ascii=False, separators=(",", ":"), sort_keys=True)
        + "\n"
    )
    return hashlib.sha256(payload.encode("utf-8")).hexdigest()


def compute_known_drift_baseline(
    packages: list[Package],
    packet_rows: list[tuple[str, str, str]],
    packet_sources: dict[tuple[str, str], list[str]],
) -> dict[str, object]:
    lock_pairs = {(package.name, package.version) for package in packages}
    packet_pairs = set(packet_sources)
    missing = sorted(lock_pairs - packet_pairs)
    stale = sorted(packet_pairs - lock_pairs)
    lock_entries = [
        [package.name, package.version, package.source, package.checksum]
        for package in packages
    ]
    return {
        "schema": BASELINE_SCHEMA,
        "lock_packages": len(packages),
        "packet_rows": len(packet_rows),
        "matched_pairs": len(lock_pairs & packet_pairs),
        "missing_pairs": len(missing),
        "stale_pairs": len(stale),
        "lock_fingerprint": fingerprint_json(lock_entries),
        "missing_fingerprint": fingerprint_json(missing),
        "stale_fingerprint": fingerprint_json(stale),
    }


def load_known_drift_baseline() -> dict[str, object]:
    try:
        text = BASELINE_PATH.read_text(encoding="utf-8")
    except FileNotFoundError as error:
        raise ValueError(
            f"known drift baseline not found: {relative(BASELINE_PATH)}; "
            f"run {PIN_COMMAND} after legal review"
        ) from error
    except (OSError, UnicodeDecodeError) as error:
        raise ValueError(
            f"could not read {relative(BASELINE_PATH)}: {error}"
        ) from error
    try:
        data = json.loads(text)
    except json.JSONDecodeError as error:
        raise ValueError(
            f"could not parse {relative(BASELINE_PATH)}: {error}"
        ) from error
    if not isinstance(data, dict):
        raise ValueError(f"{relative(BASELINE_PATH)} must contain a JSON object")
    expected = {
        "schema",
        "lock_packages",
        "packet_rows",
        "matched_pairs",
        "missing_pairs",
        "stale_pairs",
        "lock_fingerprint",
        "missing_fingerprint",
        "stale_fingerprint",
    }
    if set(data) != expected:
        raise ValueError(
            f"{relative(BASELINE_PATH)} must have exactly these keys: "
            + ", ".join(sorted(expected))
        )
    if type(data["schema"]) is not int or data["schema"] != BASELINE_SCHEMA:
        raise ValueError(
            f"{relative(BASELINE_PATH)} schema must be {BASELINE_SCHEMA}"
        )
    for key in (
        "lock_packages",
        "packet_rows",
        "matched_pairs",
        "missing_pairs",
        "stale_pairs",
    ):
        if type(data[key]) is not int or data[key] < 0:
            raise ValueError(
                f"{relative(BASELINE_PATH)} field {key} must be a non-negative integer"
            )
    for key in ("lock_fingerprint", "missing_fingerprint", "stale_fingerprint"):
        value = data[key]
        if (
            not isinstance(value, str)
            or len(value) != 64
            or any(character not in "0123456789abcdef" for character in value)
        ):
            raise ValueError(
                f"{relative(BASELINE_PATH)} field {key} must be a SHA-256 hex string"
            )
    return data


def baseline_differences(
    pinned: dict[str, object], current: dict[str, object]
) -> list[str]:
    labels = {
        "lock_packages": "Cargo.lock packages",
        "packet_rows": "existing packet rows",
        "matched_pairs": "matched name/version pairs",
        "missing_pairs": "Cargo.lock pairs absent from the packet",
        "stale_pairs": "packet versions absent from Cargo.lock",
        "lock_fingerprint": "Cargo.lock package set",
        "missing_fingerprint": "missing package/version set",
        "stale_fingerprint": "stale packet version set",
    }
    differences: list[str] = []
    for key, label in labels.items():
        if pinned[key] == current[key]:
            continue
        if key.endswith("fingerprint"):
            differences.append(f"{label} changed")
        else:
            differences.append(
                f"{label}: pinned {pinned[key]}, current {current[key]}"
            )
    return differences


def render_known_drift_baseline(baseline: dict[str, object]) -> str:
    return json.dumps(baseline, ensure_ascii=False, indent=2) + "\n"


def render_packages_csv(packages: list[Package]) -> str:
    buffer = io.StringIO(newline="")
    writer = csv.writer(buffer, lineterminator="\n")
    writer.writerow(["package", "version", "source", "checksum"])
    for package in packages:
        writer.writerow([package.name, package.version, package.source, package.checksum])
    return buffer.getvalue()


def markdown_code(value: str) -> str:
    return "`" + value.replace("|", "\\|").replace("`", "\\`") + "`"


def render_candidates_markdown(
    packages: list[Package],
    packet_rows: list[tuple[str, str, str]],
    packet_sources: dict[tuple[str, str], list[str]],
) -> str:
    lock_pairs = {(package.name, package.version) for package in packages}
    packet_pairs = set(packet_sources)
    matched = lock_pairs & packet_pairs
    missing = lock_pairs - packet_pairs
    stale = packet_pairs - lock_pairs

    candidates = [
        package for package in packages if (package.name, package.version) in missing
    ]
    stale_rows = sorted(
        (name, version, ", ".join(sorted(set(packet_sources[(name, version)]))))
        for name, version in stale
    )

    lines = [
        "# Notice candidates generated from Cargo.lock",
        "",
        f"> **{GENERATED_NOTICE}**",
        ">",
        "> This is a machine-generated review aid. It is not a notice file, legal",
        "> advice or approval. The [release-crates.csv](release-crates.csv) and",
        "> [lockfile-only-crates.csv](lockfile-only-crates.csv) inventories are",
        "> checked against Cargo.lock.",
        "",
        "## Summary",
        "",
        "| Item | Count |",
        "| --- | ---: |",
        f"| Third-party package entries in `Cargo.lock` | {len(packages)} |",
        f"| Existing packet inventory rows | {len(packet_rows)} |",
        f"| Matched name/version pairs | {len(matched)} |",
        f"| Lockfile pairs absent from the packet inventories | {len(missing)} |",
        f"| Packet versions absent from `Cargo.lock` | {len(stale)} |",
        "",
        "## Notice candidates absent from the existing packet inventories",
        "",
    ]

    if candidates:
        lines.extend(
            [
                "| Package | Version | Source |",
                "| --- | --- | --- |",
            ]
        )
        for package in candidates:
            lines.append(
                f"| {markdown_code(package.name)} | {markdown_code(package.version)} "
                f"| {markdown_code(package.source)} |"
            )
    else:
        lines.append("No candidate is absent from the existing packet inventories.")

    lines.extend(
        [
            "",
            "## Packet versions absent from `Cargo.lock`",
            "",
        ]
    )
    if stale_rows:
        lines.extend(
            [
                "| Package | Version | Packet inventory |",
                "| --- | --- | --- |",
            ]
        )
        for name, version, packet_file in stale_rows:
            lines.append(
                f"| {markdown_code(name)} | {markdown_code(version)} "
                f"| {markdown_code(packet_file)} |"
            )
    else:
        lines.append("No packet version is absent from `Cargo.lock`.")

    lines.extend(
        [
            "",
            "## Limits",
            "",
            "- This check compares package names and versions with `Cargo.lock`.",
            "- It does not decide which packages link into a release binary or which",
            "  licence text is required.",
            "- Matching a packet row does not approve it or confirm that the",
            "  inventories cover the current release tree.",
            "- The current drift is pinned in `known-drift-baseline.json`.",
            "  `--write` does not update that pin.",
            "- Release target and feature changes still need a separate review before",
            "  decisions D1-D5 can close.",
            "",
        ]
    )
    return "\n".join(lines)


def describe_counts(
    packages: list[Package],
    packet_rows: list[tuple[str, str, str]],
    packet_sources: dict[tuple[str, str], list[str]],
) -> list[str]:
    lock_pairs = {(package.name, package.version) for package in packages}
    packet_pairs = set(packet_sources)
    matched = lock_pairs & packet_pairs
    missing = lock_pairs - packet_pairs
    stale = packet_pairs - lock_pairs
    return [
        f"Third-party packages in Cargo.lock: {len(packages)}",
        f"Existing packet rows: {len(packet_rows)} "
        f"(matched name/version pairs: {len(matched)})",
        f"Notice candidates absent from packet inventories: {len(missing)}",
        f"Stale packet versions absent from Cargo.lock: {len(stale)}",
    ]


def warning_for_stale_packet(
    packages: list[Package], packet_sources: dict[tuple[str, str], list[str]]
) -> str | None:
    lock_pairs = {(package.name, package.version) for package in packages}
    packet_pairs = set(packet_sources)
    missing = len(lock_pairs - packet_pairs)
    stale = len(packet_pairs - lock_pairs)
    if missing == 0 and stale == 0:
        return None
    return (
        f"Warning: the packet inventories do not match Cargo.lock: {missing} "
        f"Cargo.lock package(s) are absent from the packet inventories and "
        f"{stale} packet version(s) are absent from Cargo.lock. This drift is "
        "pinned in known-drift-baseline.json. This check proves snapshot and "
        "baseline consistency, not legal packet coverage."
    )


def write_generated(files: list[tuple[Path, str]]) -> None:
    for path, content in files:
        try:
            path.write_bytes(content.encode("utf-8"))
        except OSError as error:
            raise ValueError(f"could not write {relative(path)}: {error}") from error


def main() -> int:
    parser = argparse.ArgumentParser(
        description=(
            "Generate or check machine-generated licence packet inventories "
            "from Cargo.lock."
        )
    )
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument(
        "--write",
        action="store_true",
        help=(
            "regenerate the committed generated files when the drift matches "
            f"the pinned baseline ({WRITE_COMMAND})"
        ),
    )
    mode.add_argument(
        "--pin-baseline",
        action="store_true",
        help=(
            "record the current drift as the reviewed known baseline "
            f"({PIN_COMMAND})"
        ),
    )
    args = parser.parse_args()

    try:
        packages = load_lock_packages()
        packet_rows, packet_sources = load_packet_coverage()
    except ValueError as error:
        print(f"Licence packet check failed: {error}", file=sys.stderr)
        return 1

    generated = [
        (PACKAGES_CSV, render_packages_csv(packages)),
        (
            CANDIDATES_MD,
            render_candidates_markdown(packages, packet_rows, packet_sources),
        ),
    ]
    counts = describe_counts(packages, packet_rows, packet_sources)
    baseline = compute_known_drift_baseline(packages, packet_rows, packet_sources)

    if args.pin_baseline:
        try:
            write_generated(
                [(BASELINE_PATH, render_known_drift_baseline(baseline))]
            )
        except ValueError as error:
            print(f"Licence packet check failed: {error}", file=sys.stderr)
            return 1
        print("Pinned current known drift baseline:")
        print(f"  {relative(BASELINE_PATH)}")
        for line in counts:
            print(line)
        print(
            "Review this baseline change before commit. It does not approve "
            "the drift."
        )
        warning = warning_for_stale_packet(packages, packet_sources)
        if warning:
            print(warning)
        return 0

    try:
        pinned = load_known_drift_baseline()
    except ValueError as error:
        print(f"Licence packet check failed: {error}", file=sys.stderr)
        for line in counts:
            print(line, file=sys.stderr)
        return 1
    differences = baseline_differences(pinned, baseline)

    if args.write:
        if differences:
            print(
                "Licence packet check failed: current drift differs from the "
                "pinned known drift baseline:",
                file=sys.stderr,
            )
            for difference in differences:
                print(f"  {difference}", file=sys.stderr)
            for line in counts:
                print(line, file=sys.stderr)
            print(
                "No generated snapshots were written. --write only regenerates "
                "files when the drift matches the pinned baseline. Update the "
                "pin only after legal review with --pin-baseline.",
                file=sys.stderr,
            )
            return 1
        try:
            write_generated(generated)
        except ValueError as error:
            print(f"Licence packet check failed: {error}", file=sys.stderr)
            return 1
        print("Wrote machine-generated licence packet snapshots:")
        for path, _ in generated:
            print(f"  {relative(path)}")
        for line in counts:
            print(line)
        print(
            f"Known drift baseline matches: {baseline['missing_pairs']} missing, "
            f"{baseline['stale_pairs']} stale."
        )
        warning = warning_for_stale_packet(packages, packet_sources)
        if warning:
            print(warning)
        return 0

    errors: list[str] = []
    if differences:
        errors.append(
            "current drift differs from pinned known-drift-baseline.json; "
            "refresh the packet evidence and update the pin after review"
        )
    for path, expected in generated:
        try:
            actual = path.read_bytes().decode("utf-8")
        except FileNotFoundError:
            errors.append(
                f"{relative(path)}: file is missing; run {WRITE_COMMAND} "
                "only when the pinned baseline matches"
            )
            continue
        except (OSError, UnicodeDecodeError) as error:
            errors.append(f"{relative(path)}: could not read file: {error}")
            continue
        if actual != expected:
            errors.append(
                f"{relative(path)}: does not match Cargo.lock or the packet "
                f"inventory; run {WRITE_COMMAND} only when the pinned baseline "
                "matches"
            )

    if errors:
        print("Licence packet check failed:", file=sys.stderr)
        for error in errors:
            print(f"  {error}", file=sys.stderr)
        for difference in differences:
            print(f"    {difference}", file=sys.stderr)
        for line in counts:
            print(line, file=sys.stderr)
        print(
                            "The packet inventories do not match Cargo.lock. The generated "
                "files and pinned baseline show the drift without approving it.",
            file=sys.stderr,
        )
        return 1

    print(
        "Licence packet generated snapshots and known drift baseline match "
        "Cargo.lock and packet coverage."
    )
    for line in counts:
        print(line)
    print(
        f"Known drift baseline matches: {baseline['missing_pairs']} missing, "
        f"{baseline['stale_pairs']} stale."
    )
    warning = warning_for_stale_packet(packages, packet_sources)
    if warning:
        print(warning)
    return 0


if __name__ == "__main__":
    sys.exit(main())
