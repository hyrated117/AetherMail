#!/usr/bin/env python3
"""Verify downloaded AetherMail release files before use.

The script checks the required release files, SHA-256 checksums, SPDX SBOM and
Sigstore bundles. It needs the cosign command in PATH, or a path passed with
--cosign. It uses only the Python standard library and cosign.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

sys.dont_write_bytecode = True

from spdx_metadata import (
    SpdxMetadataError,
    check_spdx_metadata,
    normalize_commit,
)

DEFAULT_REPO = "hyared117/AetherMail"
WORKFLOW_PATH = ".github/workflows/release.yml"
OIDC_ISSUER = "https://token.actions.githubusercontent.com"
BINARY_NAME = "aethermail-linux-x86_64"
SBOM_NAME = "aethermail-linux-x86_64.spdx.json"
CHECKSUMS_NAME = "SHA256SUMS"
REQUIRED_FILES = (BINARY_NAME, SBOM_NAME, CHECKSUMS_NAME)
SIGNED_FILES = (BINARY_NAME, SBOM_NAME, CHECKSUMS_NAME)
REQUIRED_SPDX_PACKAGES = ("sqlcipher-src", "openssl-src")
CHECKSUM_LINE = re.compile(r"^([0-9a-fA-F]{64}) [ *](.+)$")


def fail(message: str) -> None:
    print(f"error: {message}", file=sys.stderr)
    raise SystemExit(1)


def require_file(path: Path, label: str) -> None:
    if path.is_symlink():
        fail(f"{label} must not be a symbolic link: {path}")
    if not path.exists():
        fail(f"missing {label}: {path}")
    if not path.is_file():
        fail(f"{label} is not a regular file: {path}")
    if path.stat().st_size == 0:
        fail(f"{label} is empty: {path}")


def required_file_names() -> tuple[str, ...]:
    names = list(REQUIRED_FILES)
    names.extend(f"{name}.sigstore.json" for name in SIGNED_FILES)
    return tuple(names)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def read_checksums(path: Path) -> dict[str, str]:
    try:
        text = path.read_text(encoding="utf-8")
    except (OSError, UnicodeError) as error:
        fail(f"could not read {CHECKSUMS_NAME}: {error}")

    entries: dict[str, str] = {}
    for number, raw in enumerate(text.splitlines(), 1):
        line = raw.rstrip("\r")
        if not line:
            fail(f"{CHECKSUMS_NAME} line {number} is empty")
        match = CHECKSUM_LINE.fullmatch(line)
        if match is None:
            fail(f"{CHECKSUMS_NAME} line {number} is not in sha256sum format")
        digest = match.group(1).lower()
        name = match.group(2)
        if (
            name != Path(name).name
            or "\\" in name
            or name in {".", ".."}
            or name == CHECKSUMS_NAME
            or any(ord(character) < 32 for character in name)
        ):
            fail(f"{CHECKSUMS_NAME} line {number} has an unsafe file name")
        if name in entries:
            fail(f"{CHECKSUMS_NAME} lists {name} more than once")
        entries[name] = digest

    for name in (BINARY_NAME, SBOM_NAME):
        if name not in entries:
            fail(f"{CHECKSUMS_NAME} has no entry for {name}")
    return entries


def check_checksums(directory: Path, entries: dict[str, str]) -> None:
    for name, expected in sorted(entries.items()):
        path = directory / name
        require_file(path, f"file listed in {CHECKSUMS_NAME}")
        actual = sha256_file(path)
        if actual != expected:
            fail(f"SHA-256 mismatch for {name}")
    print(f"Checksums OK: {len(entries)} file(s) verified.")


def check_sbom(path: Path, commit: str) -> None:
    try:
        document = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as error:
        fail(f"could not read SPDX SBOM {path}: {error}")

    try:
        check_spdx_metadata(document, commit)
    except SpdxMetadataError as error:
        fail(str(error))
    spdx_version = document.get("spdxVersion")
    if spdx_version != "SPDX-2.3":
        fail("SBOM has no supported spdxVersion field; expected SPDX-2.3")
    packages = document.get("packages")
    if not isinstance(packages, list) or not packages:
        fail("SBOM has no packages array")

    for name in REQUIRED_SPDX_PACKAGES:
        found: list[str] = []
        for package in packages:
            if not isinstance(package, dict):
                fail("SBOM has an invalid package entry")
            if package.get("name") != name:
                continue
            version = package.get("versionInfo")
            if not isinstance(version, str) or not version:
                fail(f"SBOM entry for {name} has no versionInfo")
            found.append(version)
        if len(found) != 1:
            fail(f"SBOM must contain exactly one {name} package; found {len(found)}")
    print(f"SPDX SBOM OK: {spdx_version}.")


def validate_repo(repo: str) -> None:
    if re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", repo) is None:
        fail("--repo must use the owner/name form")


def identity_options(
    repo: str, tag: str | None, identity: str | None
) -> tuple[list[str], str]:
    if identity is not None:
        value = identity.strip()
        if not value:
            fail("--identity must not be empty")
        return ["--certificate-identity", value], value

    validate_repo(repo)
    if tag is None:
        fail("pass --tag for a release or --identity for a rehearsal build")
    value = tag.strip()
    if re.fullmatch(r"v[0-9A-Za-z._+-]+", value) is None:
        fail("--tag must look like v0.1.0 and must not contain slashes")
    exact = f"https://github.com/{repo}/{WORKFLOW_PATH}@refs/tags/{value}"
    return ["--certificate-identity", exact], exact


def find_cosign(value: str) -> str:
    found = shutil.which(value)
    if found is None:
        fail(
            "cosign was not found. Install cosign and put it in PATH, "
            "or pass its path with --cosign."
        )
    return found


def check_signatures(
    directory: Path, cosign: str, flags: list[str]
) -> None:
    for name in SIGNED_FILES:
        path = directory / name
        bundle = directory / f"{name}.sigstore.json"
        command = [
            cosign,
            "verify-blob",
            "--bundle",
            str(bundle),
            *flags,
            "--certificate-oidc-issuer",
            OIDC_ISSUER,
            str(path),
        ]
        try:
            result = subprocess.run(
                command,
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                check=False,
            )
        except OSError as error:
            fail(f"could not run cosign: {error}")
        if result.returncode != 0:
            fail(f"cosign could not verify {name}")
        print(f"Signature OK: {name}")


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description=(
            "Verify AetherMail checksums, SPDX SBOM and Sigstore signatures. "
            "Requires the cosign command."
        ),
        epilog=(
            "Install cosign before use. Pass --commit with the full release "
            "commit SHA, and --tag to pin a release tag or --identity for an "
            "exact certificate identity such as a rehearsal built from a branch."
        ),
    )
    parser.add_argument(
        "--dir",
        default="dist",
        help="directory that holds the downloaded release files (default: dist)",
    )
    identity = parser.add_mutually_exclusive_group()
    identity.add_argument(
        "--tag",
        help="release tag such as v0.1.0; pins the expected cosign identity",
    )
    identity.add_argument(
        "--identity",
        help="exact expected cosign certificate identity",
    )
    parser.add_argument(
        "--commit",
        required=True,
        help="full 40-character release commit SHA that made the SBOM",
    )
    parser.add_argument(
        "--repo",
        default=DEFAULT_REPO,
        help=f"GitHub repository in owner/name form (default: {DEFAULT_REPO})",
    )
    parser.add_argument(
        "--cosign",
        default="cosign",
        help="cosign executable name or path (default: cosign)",
    )
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    try:
        commit = normalize_commit(args.commit)
    except ValueError as error:
        fail(str(error))
    directory = Path(args.dir)
    if not directory.is_dir():
        fail(f"release directory not found: {directory}")

    flags, expected = identity_options(args.repo, args.tag, args.identity)

    for name in required_file_names():
        require_file(directory / name, f"required file {name}")
    entries = read_checksums(directory / CHECKSUMS_NAME)
    check_checksums(directory, entries)
    check_sbom(directory / SBOM_NAME, commit)

    cosign = find_cosign(args.cosign)
    check_signatures(directory, cosign, flags)
    print(f"Release verification passed for {expected}.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
