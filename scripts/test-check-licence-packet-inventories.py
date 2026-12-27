#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Tests for scripts/check-licence-packet-inventories.py helpers."""

from __future__ import annotations

import contextlib
import hashlib
import importlib.util
import io
import json
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "check-licence-packet-inventories.py"

sys.dont_write_bytecode = True


def load_script():
    spec = importlib.util.spec_from_file_location("licence_inventories", SCRIPT)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def make_archive(path: Path, files: dict[str, bytes]) -> str:
    with tarfile.open(path, "w:gz") as handle:
        for name, content in files.items():
            info = tarfile.TarInfo(f"demo-1.0.0/{name}")
            info.size = len(content)
            handle.addfile(info, io.BytesIO(content))
    return hashlib.sha256(path.read_bytes()).hexdigest()


class LicenceInventoryTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.module = load_script()

    def test_licence_file_filter(self) -> None:
        module = self.module
        self.assertTrue(module.is_licence_file("LICENSE"))
        self.assertTrue(module.is_licence_file("LICENSES/Apache-2.0.txt"))
        self.assertTrue(module.is_licence_file("src/spin/LICENSE"))
        self.assertTrue(module.is_licence_file("COPYRIGHT"))
        self.assertTrue(module.is_licence_file("NOTICES.md"))
        self.assertFalse(module.is_licence_file("openssl/crypto/x509/v3_usernotice.c"))
        self.assertFalse(module.is_licence_file("lib/libwinapi_oemlicense.a"))
        self.assertFalse(module.is_licence_file("copyright.pm"))
        self.assertFalse(module.is_licence_file("src/lib.rs"))

    def test_read_archive_returns_declared_licence_and_files(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            archive = Path(raw) / "demo-1.0.0.crate"
            checksum = make_archive(
                archive,
                {
                    "Cargo.toml": b'[package]\nname = "demo"\nversion = "1.0.0"\n'
                    b'license = "MIT"\nlicense-file = "CUSTOM.txt"\n',
                    "LICENSE": b"MIT text\n",
                    "CUSTOM.txt": b"custom licence\n",
                    "src/notice.c": b"not a licence\n",
                    "LICENSES/Apache-2.0.txt": b"Apache text\n",
                },
            )
            declared, files = module.read_archive(archive, checksum)
            self.assertEqual(declared, "MIT")
            self.assertEqual(
                set(files),
                {"LICENSE", "CUSTOM.txt", "LICENSES/Apache-2.0.txt"},
            )
            self.assertEqual(files["CUSTOM.txt"], b"custom licence\n")

    def test_read_archive_rejects_checksum_mismatch(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            archive = Path(raw) / "demo-1.0.0.crate"
            make_archive(
                archive,
                {
                    "Cargo.toml": b'[package]\nname = "demo"\nversion = "1.0.0"\n'
                    b'license = "MIT"\n',
                    "LICENSE": b"MIT text\n",
                },
            )
            with self.assertRaisesRegex(ValueError, "checksum mismatch"):
                module.read_archive(archive, "0" * 64)

    def test_missing_licence_record_accepts_current_gap_and_rejects_new(self) -> None:
        module = self.module
        rows = [
            {"package": "known", "version": "1.0.0", "license_files": ""},
            {"package": "has-file", "version": "1.0.0", "license_files": "a"},
        ]
        module.check_missing_licence_records(rows, {("known", "1.0.0")})

        new_rows = rows + [
            {"package": "new", "version": "2.0.0", "license_files": ""}
        ]
        with self.assertRaisesRegex(
            ValueError, "new packages with no licence file: new 2.0.0"
        ):
            module.check_missing_licence_records(
                new_rows, {("known", "1.0.0")}
            )
        with self.assertRaisesRegex(
            ValueError, "recorded packages that now have a licence file"
        ):
            module.check_missing_licence_records(rows[1:], {("known", "1.0.0")})

    def test_load_missing_licence_records_validates_file(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            path = Path(raw) / "known-missing.json"
            path.write_text(
                json.dumps(
                    {
                        "schema": 1,
                        "note": "Recorded gaps only.",
                        "packages": [
                            {"package": "known", "version": "1.0.0"}
                        ],
                    }
                ),
                encoding="utf-8",
            )
            self.assertEqual(
                module.load_missing_licence_records(path),
                {("known", "1.0.0")},
            )
            path.write_text(
                json.dumps(
                    {
                        "schema": 1,
                        "note": "Recorded gaps only.",
                        "packages": [
                            {"package": "known", "version": "1.0.0"},
                            {"package": "known", "version": "1.0.0"},
                        ],
                    }
                ),
                encoding="utf-8",
            )
            with self.assertRaisesRegex(ValueError, "duplicate package"):
                module.load_missing_licence_records(path)
            with self.assertRaisesRegex(ValueError, "could not read"):
                module.load_missing_licence_records(path.with_name("absent.json"))

    def test_write_refuses_new_missing_licence_package(self) -> None:
        module = self.module
        rows = [
            {"package": "new", "version": "2.0.0", "license_files": ""}
        ]
        with (
            mock.patch.object(module, "build_rows", return_value=(rows, {})),
            mock.patch.object(module, "write_packet") as write_packet,
            mock.patch.object(
                sys, "argv", ["check-licence-packet-inventories.py", "--write"]
            ),
            contextlib.redirect_stderr(io.StringIO()) as stderr,
        ):
            self.assertEqual(module.main(), 1)
        write_packet.assert_not_called()
        self.assertIn(
            "new packages with no licence file: new 2.0.0", stderr.getvalue()
        )


if __name__ == "__main__":
    unittest.main()
