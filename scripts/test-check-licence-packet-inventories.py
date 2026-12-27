#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Tests for scripts/check-licence-packet-inventories.py helpers."""

from __future__ import annotations

import hashlib
import importlib.util
import io
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path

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


if __name__ == "__main__":
    unittest.main()
