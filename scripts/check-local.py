#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Run the CI docs, workflow and Rust checks locally."""

import os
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
        "CI docs match workflow jobs and timeouts",
        [PYTHON, "scripts/check-ci-docs.py"],
    ),
    (
        "Workflow policy",
        [PYTHON, "scripts/check-workflow-policy.py"],
    ),
    (
        "Native CI Retry filters",
        [PYTHON, "scripts/test-native-retry-filters.py"],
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
    (
        "Rust docs (default features)",
        ["cargo", "doc", "--workspace", "--no-deps", "--locked"],
        {"RUSTDOCFLAGS": "-D warnings"},
    ),
    (
        "Rust docs (all features)",
        [
            "cargo",
            "doc",
            "--workspace",
            "--no-deps",
            "--locked",
            "--all-features",
        ],
        {"RUSTDOCFLAGS": "-D warnings"},
    ),
)


def main() -> int:
    failed: list[str] = []
    for name, command, *extra in CHECKS:
        print(f"== {name}", flush=True)
        print(f"   $ {' '.join(command)}", flush=True)
        env = {**os.environ, **extra[0]} if extra else None
        try:
            result = subprocess.run(command, cwd=ROOT, env=env)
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
