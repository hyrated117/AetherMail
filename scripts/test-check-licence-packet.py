#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Tests for scripts/check-licence-packet.py using a temporary packet tree."""

from __future__ import annotations

import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "check-licence-packet.py"
INVENTORY_REL = (
    Path("docs")
    / "superpowers"
    / "reviews"
    / "2026-12-15-slice-3-licence-notice-review"
    / "inventory"
)
LOCK_ONLY_CHECKSUM = "a" * 64
MATCHED_CHECKSUM = "b" * 64
NEW_PACKAGE_CHECKSUM = "c" * 64
DRIFT_CHECKSUM = "d" * 64
LOCK_TEXT = f"""version = 3

[[package]]
name = "root-app"
version = "0.1.0"

[[package]]
name = "lock-only"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "{LOCK_ONLY_CHECKSUM}"

[[package]]
name = "matched"
version = "2.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "{MATCHED_CHECKSUM}"

[[package]]
name = "new-package"
version = "3.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "{NEW_PACKAGE_CHECKSUM}"
"""
INVENTORY_FILES = {
    "release-crates.csv": "package,version\nmatched,2.0.0\n",
    "release-crates.md": (
        "# Release crates\n\n"
        "Rows: 1.\n\n"
        "| Package | Version |\n"
        "| --- | --- |\n"
        "| matched | 2.0.0 |\n"
    ),
    "lockfile-only-crates.csv": "package,version\nstale-only,0.9.0\n",
    "lockfile-only-crates.md": (
        "# Lockfile-only crates\n\n"
        "Rows: 1.\n\n"
        "| Package | Version |\n"
        "| --- | --- |\n"
        "| stale-only | 0.9.0 |\n"
    ),
}


class LicencePacketTests(unittest.TestCase):
    def make_workspace(self, raw: str) -> Path:
        root = Path(raw)
        (root / "scripts").mkdir()
        shutil.copy2(SCRIPT, root / "scripts" / SCRIPT.name)
        (root / "Cargo.lock").write_text(LOCK_TEXT, encoding="utf-8")
        inventory = root / INVENTORY_REL
        inventory.mkdir(parents=True)
        for name, content in INVENTORY_FILES.items():
            (inventory / name).write_text(content, encoding="utf-8")
        return root

    def run_script(
        self, root: Path, *args: str
    ) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [sys.executable, str(root / "scripts" / SCRIPT.name), *args],
            cwd=root,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            check=False,
        )

    def pin_and_write(self, root: Path) -> None:
        pinned = self.run_script(root, "--pin-baseline")
        self.assertEqual(pinned.returncode, 0, pinned.stderr)
        written = self.run_script(root, "--write")
        self.assertEqual(written.returncode, 0, written.stderr)

    def snapshot(self, root: Path) -> dict[str, bytes]:
        inventory = root / INVENTORY_REL
        return {
            "cargo-lock-crates.generated.csv": (
                inventory / "cargo-lock-crates.generated.csv"
            ).read_bytes(),
            "notice-candidates.generated.md": (
                inventory / "notice-candidates.generated.md"
            ).read_bytes(),
            "known-drift-baseline.json": (
                inventory / "known-drift-baseline.json"
            ).read_bytes(),
        }

    def test_pin_then_write_then_check_passes(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            root = self.make_workspace(raw)
            missing = self.run_script(root)
            self.assertNotEqual(missing.returncode, 0)
            self.assertIn("known drift baseline not found", missing.stderr)

            pinned = self.run_script(root, "--pin-baseline")
            self.assertEqual(pinned.returncode, 0, pinned.stderr)
            written = self.run_script(root, "--write")
            self.assertEqual(written.returncode, 0, written.stderr)
            checked = self.run_script(root)
            self.assertEqual(checked.returncode, 0, checked.stderr)
            self.assertIn(
                "generated snapshots and known drift baseline match",
                checked.stdout,
            )
            self.assertIn("Known drift baseline matches: 2 missing, 1 stale.", checked.stdout)

    def test_write_refuses_new_lock_package(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            root = self.make_workspace(raw)
            self.pin_and_write(root)
            before = self.snapshot(root)
            with (root / "Cargo.lock").open("a", encoding="utf-8") as handle:
                handle.write(
                    '\n[[package]]\nname = "new-drift"\nversion = "3.0.0"\n'
                    'source = "registry+https://github.com/rust-lang/crates.io-index"\n'
                    f'checksum = "{DRIFT_CHECKSUM}"\n'
                )

            refused = self.run_script(root, "--write")
            self.assertNotEqual(refused.returncode, 0)
            self.assertIn(
                "current drift differs from the pinned known drift baseline",
                refused.stderr,
            )
            self.assertIn("Cargo.lock packages: pinned 3, current 4", refused.stderr)
            self.assertEqual(self.snapshot(root), before)
            self.assertNotEqual(self.run_script(root).returncode, 0)

    def test_write_refuses_lock_checksum_change(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            root = self.make_workspace(raw)
            self.pin_and_write(root)
            before = self.snapshot(root)
            lock_path = root / "Cargo.lock"
            lock_text = lock_path.read_text(encoding="utf-8")
            lock_path.write_text(
                lock_text.replace(MATCHED_CHECKSUM, "e" * 64),
                encoding="utf-8",
            )

            refused = self.run_script(root, "--write")
            self.assertNotEqual(refused.returncode, 0)
            self.assertIn("Cargo.lock package set changed", refused.stderr)
            self.assertEqual(self.snapshot(root), before)

    def test_write_refuses_packet_coverage_change(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            root = self.make_workspace(raw)
            self.pin_and_write(root)
            before = self.snapshot(root)
            inventory = root / INVENTORY_REL
            (inventory / "release-crates.csv").write_text(
                "package,version\nmatched,2.0.0\nlock-only,1.0.0\n",
                encoding="utf-8",
            )
            (inventory / "release-crates.md").write_text(
                "# Release crates\n\n"
                "Rows: 2.\n\n"
                "| Package | Version |\n"
                "| --- | --- |\n"
                "| matched | 2.0.0 |\n"
                "| lock-only | 1.0.0 |\n",
                encoding="utf-8",
            )

            refused = self.run_script(root, "--write")
            self.assertNotEqual(refused.returncode, 0)
            self.assertIn("existing packet rows: pinned 2, current 3", refused.stderr)
            self.assertEqual(self.snapshot(root), before)

    def test_malformed_baseline_fails_check_and_write(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            root = self.make_workspace(raw)
            self.pin_and_write(root)
            before = self.snapshot(root)
            baseline = root / INVENTORY_REL / "known-drift-baseline.json"
            baseline.write_text("{", encoding="utf-8")
            before["known-drift-baseline.json"] = baseline.read_bytes()

            checked = self.run_script(root)
            self.assertNotEqual(checked.returncode, 0)
            self.assertIn("could not parse", checked.stderr)
            refused = self.run_script(root, "--write")
            self.assertNotEqual(refused.returncode, 0)
            self.assertEqual(self.snapshot(root), before)

    def test_pin_baseline_is_the_explicit_update_path(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            root = self.make_workspace(raw)
            self.pin_and_write(root)
            with (root / "Cargo.lock").open("a", encoding="utf-8") as handle:
                handle.write(
                    '\n[[package]]\nname = "new-drift"\nversion = "3.0.0"\n'
                    'source = "registry+https://github.com/rust-lang/crates.io-index"\n'
                    f'checksum = "{DRIFT_CHECKSUM}"\n'
                )
            self.assertNotEqual(self.run_script(root, "--write").returncode, 0)
            pinned = self.run_script(root, "--pin-baseline")
            self.assertEqual(pinned.returncode, 0, pinned.stderr)
            self.assertNotEqual(self.run_script(root).returncode, 0)
            written = self.run_script(root, "--write")
            self.assertEqual(written.returncode, 0, written.stderr)
            checked = self.run_script(root)
            self.assertEqual(checked.returncode, 0, checked.stderr)
            self.assertIn(
                "Known drift baseline matches: 3 missing, 1 stale.",
                checked.stdout,
            )


if __name__ == "__main__":
    unittest.main()
