#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Make a clean-tree SPDX SBOM with Syft v1.57.2 and validate it.

The command requires a clean Git tree. It exports HEAD to a temporary
directory, runs the pinned Syft version on that directory, and writes the
SPDX JSON artifact to dist/aethermail-linux-x86_64.spdx.json. It then runs
scripts/check-spdx-sbom.py with the HEAD commit. It exits with status 1 on
any error. This script records no decision and approves nothing.
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True

from spdx_metadata import (
    PINNED_SYFT_VERSION,
    SOURCE_NAME_PREFIX,
    normalize_commit,
)

ROOT = Path(__file__).resolve().parent.parent
CHECK_SCRIPT = Path(__file__).resolve().parent / "check-spdx-sbom.py"
DEFAULT_OUTPUT = Path("dist") / "aethermail-linux-x86_64.spdx.json"
RELEASE_INVENTORY = (
    "docs/superpowers/reviews/"
    "2026-12-15-slice-3-licence-notice-review/"
    "inventory/release-crates.csv"
)


def fail(message: str) -> None:
    print(f"error: {message}", file=sys.stderr)
    raise SystemExit(1)


def read_head(root: Path) -> str:
    try:
        result = subprocess.run(
            ["git", "rev-parse", "--verify", "HEAD"],
            cwd=root,
            text=True,
            capture_output=True,
            check=False,
        )
    except OSError as error:
        fail(f"could not run git: {error}")
    if result.returncode != 0:
        fail("could not read the current HEAD commit")
    commit = result.stdout.strip().lower()
    try:
        return normalize_commit(commit)
    except ValueError:
        fail(f"HEAD is not a full 40-character SHA: {commit!r}")


def require_clean_tree(root: Path) -> None:
    try:
        result = subprocess.run(
            ["git", "status", "--porcelain", "--untracked-files=normal"],
            cwd=root,
            text=True,
            capture_output=True,
            check=False,
        )
    except OSError as error:
        fail(f"could not run git: {error}")
    if result.returncode != 0:
        fail("could not read the Git working tree status")
    if result.stdout.strip():
        fail("working tree is not clean; commit or remove changes first")


def check_syft_version(syft: str) -> None:
    try:
        result = subprocess.run(
            [syft, "version", "-o", "json"],
            text=True,
            capture_output=True,
            check=False,
        )
    except FileNotFoundError:
        fail(f"Syft v{PINNED_SYFT_VERSION} is not installed: {syft}")
    except OSError as error:
        fail(f"could not run Syft {syft!r}: {error}")
    if result.returncode != 0:
        fail(f"could not read the Syft version from {syft!r}")
    try:
        data = json.loads(result.stdout)
    except json.JSONDecodeError:
        fail(f"Syft version output is not valid JSON: {syft!r}")
    application = data.get("application") if isinstance(data, dict) else None
    version = data.get("version") if isinstance(data, dict) else None
    if application != "syft" or version != PINNED_SYFT_VERSION:
        fail(
            f"this check needs Syft v{PINNED_SYFT_VERSION}; "
            f"found {application!r} version {version!r}"
        )


def snapshot_head(root: Path, destination: Path) -> None:
    archive = destination.parent / "head.tar"
    try:
        result = subprocess.run(
            [
                "git",
                "archive",
                "--format=tar",
                f"--output={archive}",
                "HEAD",
            ],
            cwd=root,
            text=True,
            capture_output=True,
            check=False,
        )
        if result.returncode != 0:
            fail("could not export HEAD to a clean temporary tree")
        destination.mkdir()
        with tarfile.open(archive) as handle:
            handle.extractall(destination, filter="data")
    except (OSError, tarfile.TarError) as error:
        fail(f"could not make the clean temporary tree: {error}")


def generate_sbom(
    syft: str, snapshot: Path, output: Path, commit: str
) -> None:
    environment = os.environ.copy()
    environment["SYFT_SOURCE_NAME"] = f"{SOURCE_NAME_PREFIX}{commit}"
    try:
        output.parent.mkdir(parents=True, exist_ok=True)
    except OSError as error:
        fail(f"could not create the SBOM output directory: {error}")
    try:
        result = subprocess.run(
            [
                syft,
                "scan",
                f"dir:{snapshot}",
                "-o",
                f"spdx-json={output}",
                "--quiet",
            ],
            cwd=snapshot,
            env=environment,
            check=False,
        )
    except OSError as error:
        fail(f"could not run Syft: {error}")
    if result.returncode != 0:
        try:
            output.unlink(missing_ok=True)
        except OSError:
            pass
        fail(f"Syft failed with exit status {result.returncode}")
    if not output.is_file() or output.stat().st_size == 0:
        fail(f"Syft did not write the SPDX SBOM: {output}")


def validate_sbom(snapshot: Path, output: Path, commit: str) -> None:
    lock = snapshot / "Cargo.lock"
    inventory = snapshot / RELEASE_INVENTORY
    for path, label in ((lock, "Cargo.lock"), (inventory, "release inventory")):
        if not path.is_file():
            fail(f"HEAD has no {label}: {path}")
    command = [
        sys.executable,
        str(CHECK_SCRIPT),
        str(lock),
        str(output),
        "--release-inventory",
        str(inventory),
        "--commit",
        commit,
    ]
    try:
        result = subprocess.run(command, cwd=snapshot, check=False)
    except OSError as error:
        fail(f"could not run the SPDX SBOM check: {error}")
    if result.returncode != 0:
        fail(f"SPDX SBOM check failed with exit status {result.returncode}")


def main() -> int:
    parser = argparse.ArgumentParser(
        description=(
            "Make a clean-tree SPDX SBOM with Syft v1.57.2 and run "
            "scripts/check-spdx-sbom.py on it."
        )
    )
    parser.add_argument(
        "--syft",
        default="syft",
        help="path to the Syft v1.57.2 executable (default: syft)",
    )
    parser.add_argument(
        "--output",
        default=None,
        help=(
            "path for the SPDX JSON file "
            f"(default: {DEFAULT_OUTPUT.as_posix()})"
        ),
    )
    args = parser.parse_args()

    output = (
        Path(args.output).resolve()
        if args.output is not None
        else ROOT / DEFAULT_OUTPUT
    )
    require_clean_tree(ROOT)
    commit = read_head(ROOT)
    check_syft_version(args.syft)

    with tempfile.TemporaryDirectory(prefix="aethermail-sbom-") as raw:
        snapshot = Path(raw) / "source"
        snapshot_head(ROOT, snapshot)
        generate_sbom(args.syft, snapshot, output, commit)
        validate_sbom(snapshot, output, commit)

    print(f"Clean-tree SPDX SBOM passed: {output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
