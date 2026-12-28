#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Run the CI docs, workflow and Rust checks locally."""

import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PYTHON = sys.executable

CHECKS = (
    (
        "Markdown links and anchors",
        [PYTHON, "scripts/check-docs-links.py"],
    ),
    (
        "Status documents match code features",
        [PYTHON, "scripts/check-status-docs.py"],
    ),
    (
        "Slice 3 email packet matches bundle note",
        [PYTHON, "scripts/check-slice-3-email-packet.py"],
    ),
    (
        "Licence packet snapshots and known drift baseline",
        [PYTHON, "scripts/check-licence-packet.py"],
    ),
    (
        "Licence baseline guard tests",
        [PYTHON, "scripts/test-check-licence-packet.py"],
    ),
    (
        "Licence packet inventories match Cargo.lock and archives",
        [PYTHON, "scripts/check-licence-packet-inventories.py"],
    ),
    (
        "Licence inventory check tests",
        [PYTHON, "scripts/test-check-licence-packet-inventories.py"],
    ),
    (
        "Release verifier tests",
        [PYTHON, "scripts/test-verify-release.py"],
    ),
    (
        "Release readiness check tests",
        [PYTHON, "scripts/test-check-release-readiness.py"],
    ),
    (
        "SPDX SBOM check tests",
        [PYTHON, "scripts/test-check-spdx-sbom.py"],
    ),
    (
        "Local clean-tree SBOM command tests",
        [PYTHON, "scripts/test-check-local-sbom.py"],
    ),
    (
        "CI docs match workflow jobs and timeouts",
        [PYTHON, "scripts/check-ci-docs.py"],
    ),
    (
        "Workflow policy",
        [PYTHON, "scripts/check-workflow-policy.py"],
    ),
    ("actionlint", ["actionlint"]),
    ("zizmor", ["zizmor", "--collect=workflows", "."]),
    (
        "Rust formatting",
        ["cargo", "fmt", "--all", "--", "--check"],
    ),
    (
        "Rust lint",
        [
            "cargo",
            "clippy",
            "--workspace",
            "--all-targets",
            "--locked",
            "--",
            "-D",
            "warnings",
        ],
    ),
    (
        "Rust tests",
        ["cargo", "test", "--workspace", "--all-targets", "--locked"],
    ),
    (
        "Rust doc tests",
        ["cargo", "test", "--workspace", "--doc", "--locked"],
    ),
)


def main() -> int:
    failed: list[str] = []
    for name, command in CHECKS:
        print(f"== {name}", flush=True)
        print(f"   $ {' '.join(command)}", flush=True)
        try:
            result = subprocess.run(command, cwd=ROOT)
        except FileNotFoundError:
            print(f"FAIL {name}: {command[0]} is not installed", file=sys.stderr)
            failed.append(name)
            continue
        except OSError as error:
            print(f"FAIL {name}: {error}", file=sys.stderr)
            failed.append(name)
            continue
        if result.returncode != 0:
            print(f"FAIL {name}: exit status {result.returncode}", file=sys.stderr)
            failed.append(name)

    if failed:
        print(
            f"Local checks failed ({len(failed)} of {len(CHECKS)}): "
            + ", ".join(failed),
            file=sys.stderr,
        )
        return 1
    print(f"All {len(CHECKS)} local checks passed.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
