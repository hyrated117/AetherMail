#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Tests for scripts/verify-release.py using temporary files and a fake cosign."""

from __future__ import annotations

import hashlib
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "verify-release.py"
BINARY_NAME = "aethermail-linux-x86_64"
SBOM_NAME = "aethermail-linux-x86_64.spdx.json"
CHECKSUMS_NAME = "SHA256SUMS"


def write_release(
    directory: Path,
    *,
    corrupt_checksum: bool = False,
    bad_sbom: bool = False,
) -> Path:
    binary = b"test release binary\n"
    sbom = {
        "spdxVersion": "SPDX-2.3",
        "packages": [] if bad_sbom else [
            {"name": "sqlcipher-src", "versionInfo": "4.20.0"},
            {"name": "openssl-src", "versionInfo": "300.5.0"},
        ],
    }
    (directory / BINARY_NAME).write_bytes(binary)
    (directory / SBOM_NAME).write_text(json.dumps(sbom), encoding="utf-8")
    binary_digest = hashlib.sha256(binary).hexdigest()
    sbom_digest = hashlib.sha256((directory / SBOM_NAME).read_bytes()).hexdigest()
    if corrupt_checksum:
        binary_digest = "0" * 64
    (directory / CHECKSUMS_NAME).write_text(
        f"{binary_digest}  {BINARY_NAME}\n{sbom_digest}  {SBOM_NAME}\n",
        encoding="utf-8",
    )
    for name in (BINARY_NAME, SBOM_NAME, CHECKSUMS_NAME):
        (directory / f"{name}.sigstore.json").write_text("{}\n", encoding="utf-8")

    fake_cosign = directory / "fake-cosign"
    fake_cosign.write_text(
        "#!/bin/sh\n"
        'printf \'%s\\n\' "$@" >> "$(dirname "$0")/cosign-args.txt"\n'
        "exit 0\n",
        encoding="utf-8",
    )
    fake_cosign.chmod(0o755)
    return fake_cosign


class VerifyReleaseTests(unittest.TestCase):
    def run_verifier(
        self, directory: Path, fake_cosign: Path, *args: str
    ) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [
                sys.executable,
                str(SCRIPT),
                "--dir",
                str(directory),
                "--cosign",
                str(fake_cosign),
                *args,
            ],
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            check=False,
        )

    def test_exact_tag_passes_and_uses_exact_identity(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            directory = Path(raw)
            fake = write_release(directory)
            result = self.run_verifier(directory, fake, "--tag", "v0.1.0")
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn(
                "https://github.com/hyared117/AetherMail/.github/workflows/release.yml@refs/tags/v0.1.0",
                result.stdout,
            )
            args = (directory / "cosign-args.txt").read_text(encoding="utf-8")
            self.assertIn("--certificate-identity\n", args)
            self.assertNotIn("--certificate-identity-regexp", args)

    def test_missing_tag_or_identity_fails(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            directory = Path(raw)
            fake = write_release(directory)
            result = self.run_verifier(directory, fake)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("pass --tag", result.stderr)

    def test_checksum_mismatch_fails(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            directory = Path(raw)
            fake = write_release(directory, corrupt_checksum=True)
            result = self.run_verifier(directory, fake, "--tag", "v0.1.0")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("SHA-256 mismatch", result.stderr)

    def test_bad_sbom_fails(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            directory = Path(raw)
            fake = write_release(directory, bad_sbom=True)
            result = self.run_verifier(directory, fake, "--tag", "v0.1.0")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("SBOM", result.stderr)


if __name__ == "__main__":
    unittest.main()
