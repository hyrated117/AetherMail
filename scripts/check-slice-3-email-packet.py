#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Check that the slice 3 email packet matches the pinned bundle note.

The bundle note is the source of truth for the bundle file, commit and
SHA-256. This check fails when the email packet has a missing, changed or
stale value, so a future bundle update cannot leave the draft out of date.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
NOTE_PATH = ROOT / "docs/superpowers/reviews/2026-12-18-slice-3-offline-evidence-bundle.md"
PACKET_PATH = ROOT / "docs/slice-3-email-packet-draft.md"

NOTE_COMMIT_RE = re.compile(
    r"^\|\s*Commit in the bundle\s*\|\s*`([0-9a-f]{40})`"
    r"(?:\s*\(`([0-9a-f]{7,40})`\))?\s*\|",
    re.MULTILINE,
)
NOTE_FILE_RE = re.compile(r"^\|\s*Bundle file\s*\|\s*`([^`]+)`\s*\|", re.MULTILINE)
NOTE_SHA_RE = re.compile(
    r"^\|\s*Bundle SHA-256\s*\|\s*`([0-9a-f]{64})`\s*\|",
    re.MULTILINE,
)

COMMIT_RE = re.compile(r"(?<![0-9a-f])[0-9a-f]{40}(?![0-9a-f])")
SHA_RE = re.compile(r"(?<![0-9a-f])[0-9a-f]{64}(?![0-9a-f])")
SHORT_COMMIT_RE = re.compile(r"\(`?([0-9a-f]{7,40})`?\)")
PATH_REF_RE = re.compile(
    r"(?:[A-Za-z0-9_.-]+/)*slice-3-review-evidence-[0-9a-f]{7,40}\.tar\.gz"
)

LEGAL_MARKER = "## Email 1: Legal reviewer"
MAINTAINER_MARKER = "## Email 2: Maintainer reviewer"


def parse_note(text: str) -> tuple[str, str, str]:
    commit_match = NOTE_COMMIT_RE.search(text)
    file_match = NOTE_FILE_RE.search(text)
    sha_match = NOTE_SHA_RE.search(text)
    if not commit_match or not file_match or not sha_match:
        raise ValueError("bundle note is missing the file, commit or SHA-256 value")

    commit = commit_match.group(1)
    short = commit_match.group(2)
    if short is not None and not commit.startswith(short):
        raise ValueError("bundle note short commit does not match the full commit")

    bundle_path = file_match.group(1)
    filename = Path(bundle_path).name
    file_match_value = re.fullmatch(
        r"slice-3-review-evidence-([0-9a-f]{7,40})\.tar\.gz", filename
    )
    if not file_match_value or not commit.startswith(file_match_value.group(1)):
        raise ValueError("bundle note file name does not match the commit")

    return bundle_path, commit, sha_match.group(1)


def check(note_text: str, packet_text: str) -> list[str]:
    try:
        bundle_path, commit, sha256 = parse_note(note_text)
    except ValueError as error:
        return [str(error)]

    filename = Path(bundle_path).name
    short = commit[:7]
    errors: list[str] = []

    commit_refs = set(COMMIT_RE.findall(packet_text))
    if commit_refs != {commit}:
        errors.append(
            f"commit in email packet does not match bundle note: expected {commit}, "
            f"found {sorted(commit_refs) or ['none']}"
        )

    sha_refs = set(SHA_RE.findall(packet_text))
    if sha_refs != {sha256}:
        errors.append(
            f"SHA-256 in email packet does not match bundle note: expected {sha256}, "
            f"found {sorted(sha_refs) or ['none']}"
        )

    short_refs = set(SHORT_COMMIT_RE.findall(packet_text))
    if short_refs != {short}:
        errors.append(
            f"short commit in email packet does not match bundle note: expected {short}, "
            f"found {sorted(short_refs) or ['none']}"
        )

    path_refs = set(PATH_REF_RE.findall(packet_text))
    for reference in sorted(path_refs):
        if "/" in reference:
            if reference != bundle_path:
                errors.append(
                    f"bundle path in email packet does not match bundle note: "
                    f"expected {bundle_path}, found {reference}"
                )
        elif reference != filename:
            errors.append(
                f"bundle file in email packet does not match bundle note: "
                f"expected {filename}, found {reference}"
            )
    if bundle_path not in packet_text:
        errors.append(f"bundle note path is missing from email packet: {bundle_path}")

    if LEGAL_MARKER not in packet_text or MAINTAINER_MARKER not in packet_text:
        errors.append("email packet is missing the legal or maintainer email section")
        return errors

    legal_start = packet_text.index(LEGAL_MARKER)
    maintainer_start = packet_text.index(MAINTAINER_MARKER, legal_start)
    sections = {
        "shared details": packet_text[:legal_start],
        "legal email": packet_text[legal_start:maintainer_start],
        "maintainer email": packet_text[maintainer_start:],
    }
    for name, section in sections.items():
        for label, expected in [
            ("bundle file", filename),
            ("commit", commit),
            ("SHA-256", sha256),
        ]:
            if expected not in section:
                errors.append(f"{name} is missing the bundle note {label}: {expected}")

    return errors


def main() -> int:
    try:
        note_text = NOTE_PATH.read_text(encoding="utf-8")
        packet_text = PACKET_PATH.read_text(encoding="utf-8")
    except OSError as error:
        print(f"Slice 3 email packet check failed: {error}", file=sys.stderr)
        return 1

    errors = check(note_text, packet_text)
    if errors:
        print("Slice 3 email packet check failed:", file=sys.stderr)
        for error in errors:
            print(f"  {error}", file=sys.stderr)
        return 1

    print("Slice 3 email packet matches the bundle note file, commit and SHA-256.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
