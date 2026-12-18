#!/usr/bin/env python3
"""Build one offline evidence bundle for the slice 3 review.

The bundle is a gzip-compressed tar file with a fixed file order, fixed
timestamps and fixed owners, so the same commit gives the same checksum.
It contains:
  - BUNDLE-METADATA.md: commit hash, date, file count and scope
  - SHA256SUMS: SHA-256 for every other file in the bundle, one per line
  - the slice 3 review files at that commit

It records no decision, approval or gate status.

Usage:
  python3 scripts/make-slice-3-evidence-bundle.py [--commit <hash>]
"""

from __future__ import annotations

import argparse
import gzip
import hashlib
import io
import subprocess
import sys
import tarfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# Paths that hold slice 3 review records and the records they link to.
INCLUDE_PREFIXES = [
    "docs/superpowers/reviews/",
]
INCLUDE_FILES = [
    "docs/review-status.md",
    "docs/slice-3-reviewer-messages-draft.md",
    "docs/review-outcome-guide.md",
    "docs/review-outcome-sign-off-template.md",
    "docs/pre-release-verification-checklist.md",
    "docs/superpowers/specs/2026-12-15-sqlcipher-build-spike-report.md",
    "docs/superpowers/plans/2026-12-15-encrypted-local-storage-slice-1-plan.md",
    "docs/superpowers/plans/2026-12-15-encrypted-local-storage-slice-2-plan.md",
    "docs/superpowers/plans/2026-12-15-encrypted-local-storage-slice-3-plan.md",
]


def git(*args: str) -> bytes:
    return subprocess.check_output(["git", *args], cwd=ROOT)


def tracked_files(commit: str) -> list[str]:
    raw = git("ls-tree", "-r", "--name-only", commit, "--", *INCLUDE_PREFIXES, *INCLUDE_FILES)
    return sorted(set(raw.decode("utf-8").splitlines()))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--commit", default="HEAD", help="commit to bundle (default: HEAD)")
    parser.add_argument(
        "--out",
        default=None,
        help="output path (default: dist/slice-3-review-evidence-<short hash>.tar.gz)",
    )
    args = parser.parse_args()

    full = git("rev-parse", "--verify", f"{args.commit}^{{commit}}").decode().strip()
    short = full[:7]
    out = Path(
        args.out or ROOT / "dist" / f"slice-3-review-evidence-{short}.tar.gz"
    ).resolve()
    out.parent.mkdir(parents=True, exist_ok=True)

    files = tracked_files(full)
    if not files:
        print("no files to bundle", file=sys.stderr)
        return 1

    # Read every file from the commit, not the working tree.
    contents: dict[str, bytes] = {}
    for path in files:
        contents[path] = git("show", f"{full}:{path}")

    sums = "".join(
        f"{hashlib.sha256(contents[path]).hexdigest()}  {path}\n" for path in files
    )

    metadata = (
        "# Slice 3 Review Offline Evidence Bundle\n\n"
        f"Commit: `{full}`\n\n"
        f"Review files: {len(files)}\n\n"
        "This bundle holds slice 3 review records and the records they link\n"
        "to, as stored in the commit above. It records no decision, approval\n"
        "or gate change. All open slice 3 gates stay open.\n\n"
        "Verify after extract:\n\n"
        "    sha256sum -c SHA256SUMS\n\n"
        "The source records control. This bundle is a copy of those records.\n"
    )

    members: list[tuple[str, bytes]] = [
        ("BUNDLE-METADATA.md", metadata.encode("utf-8")),
        ("SHA256SUMS", sums.encode("utf-8")),
    ]
    members += [(path, contents[path]) for path in files]
    members.sort(key=lambda item: item[0])

    tar_buffer = io.BytesIO()
    with tarfile.open(fileobj=tar_buffer, mode="w", format=tarfile.PAX_FORMAT) as tar:
        for name, data in members:
            info = tarfile.TarInfo(name=name)
            info.size = len(data)
            info.mtime = 0
            info.mode = 0o644
            info.uid = 0
            info.gid = 0
            info.uname = ""
            info.gname = ""
            tar.addfile(info, io.BytesIO(data))

    with open(out, "wb") as raw:
        with gzip.GzipFile(filename="", mode="wb", fileobj=raw, mtime=0) as gz:
            gz.write(tar_buffer.getvalue())

    digest = hashlib.sha256(out.read_bytes()).hexdigest()
    print(f"bundle: {out}")
    print(f"commit: {full}")
    print(f"files: {len(files)}")
    print(f"sha256: {digest}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
