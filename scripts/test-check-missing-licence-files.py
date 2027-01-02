#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Tests for the missing licence file guard."""

from __future__ import annotations

import csv
import importlib.util
import io
import json
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "check-missing-licence-files.py"

sys.dont_write_bytecode = True


def load_script():
    spec = importlib.util.spec_from_file_location("missing_licence_files", SCRIPT)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


EXPECTED_BASELINE = {
    ("bitcoin_hashes", "0.14.101"),
    ("crc-catalog", "2.5.0"),
    ("filedescriptor", "0.8.3"),
    ("instability", "0.3.14"),
    ("r-efi", "5.3.0"),
    ("r-efi", "7.2.0"),
    ("ratatui-termina", "0.1.0"),
    ("rsqlite-vfs", "0.2.0"),
    ("termwiz", "0.23.3"),
    ("tinyvec", "1.13.3"),
    ("valuable", "0.1.1"),
    ("vtparse", "0.6.2"),
    ("wezterm-bidi", "0.2.3"),
    ("wezterm-blob-leases", "0.1.1"),
    ("wezterm-color-types", "0.3.0"),
    ("wezterm-dynamic", "0.2.1"),
    ("wezterm-dynamic-derive", "0.1.1"),
    ("wezterm-input-types", "0.1.0"),
    ("winapi-i686-pc-windows-gnu", "0.4.0"),
    ("winapi-x86_64-pc-windows-gnu", "0.4.0"),
}


class MissingLicenceFileTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.module = load_script()

    def write_inventory(self, root: Path, name: str, rows: list[str]) -> Path:
        path = root / name
        path.write_text(
            "package,version,license_files\r\n" + "".join(rows),
            encoding="utf-8",
        )
        return path

    def write_baseline(self, root: Path, packages: list[tuple[str, str]]) -> Path:
        path = root / "baseline.json"
        path.write_text(
            json.dumps(
                {
                    "packages": [
                        {"package": package, "version": version}
                        for package, version in packages
                    ]
                }
            ),
            encoding="utf-8",
        )
        return path

    def test_missing_markers(self) -> None:
        module = self.module
        for value in ("", "   ", "NONE IN CRATE", "none in crate", "none"):
            with self.subTest(value=value):
                self.assertTrue(module.has_no_licence_file(value))
        self.assertFalse(module.has_no_licence_file("LICENSE"))
        self.assertFalse(module.has_no_licence_file("NONE IN CRATE;LICENSE"))

    def test_new_missing_package_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            inventory = self.write_inventory(
                root,
                "release-crates.csv",
                ["newcrate,1.0.0,\r\n"],
            )
            baseline = self.write_baseline(root, [("other", "1.0.0")])
            errors, total, missing, _ = module.check(
                (("release", inventory),), baseline
            )
            self.assertEqual(total, 1)
            self.assertEqual(missing, 1)
            self.assertEqual(len(errors), 1)
            self.assertIn("newcrate 1.0.0", errors[0])
            self.assertIn("has no licence file", errors[0])

    def test_baseline_covered_missing_passes(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            inventory = self.write_inventory(
                root,
                "release-crates.csv",
                ["known,1.0.0,NONE IN CRATE\r\n"],
            )
            baseline = self.write_baseline(root, [("known", "1.0.0")])
            errors, _, missing, entries = module.check(
                (("release", inventory),), baseline
            )
            self.assertEqual(errors, [])
            self.assertEqual(missing, 1)
            self.assertEqual(entries, 1)

    def test_resolved_baseline_entry_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            inventory = self.write_inventory(
                root,
                "release-crates.csv",
                ["known,1.0.0,LICENSE\r\n"],
            )
            baseline = self.write_baseline(root, [("known", "1.0.0")])
            errors, _, _, _ = module.check((("release", inventory),), baseline)
            self.assertEqual(len(errors), 1)
            self.assertIn("now has a licence file", errors[0])

    def test_baseline_entry_absent_from_inventory_is_allowed(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            inventory = self.write_inventory(
                root,
                "release-crates.csv",
                ["other,1.0.0,LICENSE\r\n"],
            )
            baseline = self.write_baseline(root, [("absent", "9.9.9")])
            errors, _, _, entries = module.check(
                (("release", inventory),), baseline
            )
            self.assertEqual(errors, [])
            self.assertEqual(entries, 1)

    def test_duplicate_baseline_entry_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            baseline = self.write_baseline(
                root, [("known", "1.0.0"), ("known", "1.0.0")]
            )
            with self.assertRaises(ValueError):
                module.load_baseline(baseline)

    def test_baseline_without_packages_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            path = Path(raw) / "baseline.json"
            path.write_text("{}", encoding="utf-8")
            with self.assertRaises(ValueError):
                module.load_baseline(path)

    def test_baseline_with_bad_entry_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            path = Path(raw) / "baseline.json"
            path.write_text(
                '{"packages": [{"package": "known"}]}', encoding="utf-8"
            )
            with self.assertRaises(ValueError):
                module.load_baseline(path)

    def test_inventory_missing_column_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            path = Path(raw) / "inventory.csv"
            path.write_text("package,version\r\nknown,1.0.0\r\n", encoding="utf-8")
            with self.assertRaises(ValueError):
                module.load_inventory("release", path)

    def test_duplicate_inventory_package_fails(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            first = self.write_inventory(
                root, "one.csv", ["known,1.0.0,LICENSE\r\n"]
            )
            second = self.write_inventory(
                root, "two.csv", ["known,1.0.0,LICENSE\r\n"]
            )
            baseline = self.write_baseline(root, [])
            with self.assertRaises(ValueError):
                module.check(
                    (("release", first), ("lockfile-only", second)), baseline
                )

    def test_repository_baseline_records_twenty_and_passes(self) -> None:
        module = self.module
        baseline = module.load_baseline(module.BASELINE)
        self.assertEqual(baseline, EXPECTED_BASELINE)
        errors, total, missing, entries = module.check()
        self.assertEqual(errors, [])
        self.assertEqual(total, 353)
        self.assertEqual(missing, 20)
        self.assertEqual(entries, 20)
        stdout = io.StringIO()
        with redirect_stdout(stdout):
            self.assertEqual(module.main(), 0)
        self.assertIn("baseline (20 entries)", stdout.getvalue())

    def test_repository_licence_files_exist(self) -> None:
        module = self.module
        base = module.BASE
        for scope, path in module.INVENTORIES:
            with path.open(newline="", encoding="utf-8-sig") as handle:
                for row in csv.DictReader(handle):
                    files = row.get("license_files") or ""
                    if module.has_no_licence_file(files):
                        continue
                    for relative in files.split(";"):
                        relative = relative.strip()
                        if not relative:
                            continue
                        self.assertTrue(
                            (base / relative).is_file(),
                            f"{scope}: {row['package']} {row['version']} "
                            f"licence file {relative} is missing",
                        )

    def test_main_fails_on_new_gap(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            inventory = self.write_inventory(
                root, "release-crates.csv", ["newcrate,1.0.0,\r\n"]
            )
            baseline = self.write_baseline(root, [])
            stderr = io.StringIO()
            with (
                mock.patch.object(module, "INVENTORIES", (("release", inventory),)),
                mock.patch.object(module, "BASELINE", baseline),
                redirect_stderr(stderr),
            ):
                self.assertEqual(module.main(), 1)
            self.assertIn("newcrate 1.0.0", stderr.getvalue())


if __name__ == "__main__":
    unittest.main()
