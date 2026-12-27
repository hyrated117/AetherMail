#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Tests for the pre-tag release readiness check."""

from __future__ import annotations

import importlib.util
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "check-release-readiness.py"

sys.dont_write_bytecode = True


def load_script():
    spec = importlib.util.spec_from_file_location("release_readiness", SCRIPT)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


class FakeResponse(io.BytesIO):
    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()


def make_opener(responses):
    requested = []

    def opener(request, timeout=30):
        url = request.full_url
        requested.append(request)
        if url not in responses:
            raise AssertionError(f"unexpected URL {url}")
        return FakeResponse(json.dumps(responses[url]).encode())

    return opener, requested


class TagVersionTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.module = load_script()

    def test_release_tag_returns_version(self) -> None:
        module = self.module
        self.assertEqual(module.tag_version("v0.1.0"), "0.1.0")
        self.assertEqual(module.tag_version("v1.2.3-rc.1"), "1.2.3-rc.1")

    def test_invalid_tag_rejected(self) -> None:
        module = self.module
        for tag in ("0.1.0", "v1.2", "v1.2.3.4", "release-1", "v"):
            with self.subTest(tag=tag):
                with self.assertRaises(ValueError):
                    module.tag_version(tag)

    def test_app_version_uses_workspace_version(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            (root / "cli").mkdir()
            (root / "Cargo.toml").write_text(
                '[workspace.package]\nversion = "0.2.0"\n', encoding="utf-8"
            )
            (root / "cli" / "Cargo.toml").write_text(
                '[package]\nname = "aethermail-cli"\n'
                "version.workspace = true\n",
                encoding="utf-8",
            )
            self.assertEqual(module.load_app_version(root), "0.2.0")

    def test_app_version_uses_literal_version(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            (root / "cli").mkdir()
            (root / "Cargo.toml").write_text(
                '[workspace.package]\nversion = "0.2.0"\n', encoding="utf-8"
            )
            (root / "cli" / "Cargo.toml").write_text(
                '[package]\nname = "aethermail-cli"\nversion = "0.3.0"\n',
                encoding="utf-8",
            )
            self.assertEqual(module.load_app_version(root), "0.3.0")

    def test_lockfile_version_must_match(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            (root / "Cargo.lock").write_text(
                '[[package]]\nname = "aethermail-cli"\nversion = "0.1.0"\n',
                encoding="utf-8",
            )
            module.check_lockfile_version("0.1.0", root)
            with self.assertRaises(ValueError):
                module.check_lockfile_version("0.2.0", root)


class RepositorySlugTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.module = load_script()

    def test_remote_urls(self) -> None:
        module = self.module
        cases = {
            "https://github.com/owner/repo.git": "owner/repo",
            "https://github.com/owner/repo": "owner/repo",
            "git@github.com:owner/repo.git": "owner/repo",
            "ssh://git@github.com/owner/repo.git": "owner/repo",
        }
        for remote, expected in cases.items():
            with self.subTest(remote=remote):
                self.assertEqual(module.slug_from_remote(remote), expected)

    def test_unknown_remote_rejected(self) -> None:
        module = self.module
        with self.assertRaises(ValueError):
            module.slug_from_remote("/local/path/repo")


def workflow_run(records, run_id, *, conclusion="success", status="completed"):
    return {
        "id": run_id,
        "head_sha": records.commit,
        "event": "push",
        "head_branch": "main",
        "status": status,
        "conclusion": conclusion,
        "created_at": "2026-12-27T00:00:00Z",
    }


ALL_CI_JOB_NAMES = [
    "Format, lint and test",
    "Check x86_64-apple-darwin security crate",
    "Check x86_64-pc-windows-msvc security crate",
    "Dependency policy",
    "Missing licence files",
    "Check SPDX SBOM coverage",
]
ALL_JOB_NAMES = ALL_CI_JOB_NAMES + ["Analyze Rust"]


class RequiredChecksTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.module = load_script()

    def build(self, records):
        api = "https://api.example"
        repo = "owner/repo"
        commit = records.commit
        responses = {}
        for workflow, run_id, job_names in records.workflows:
            runs_url = (
                f"{api}/repos/{repo}/actions/workflows/{workflow}/runs"
                f"?head_sha={commit}&per_page=100"
            )
            runs = records.runs.get(workflow, [])
            responses[runs_url] = {"workflow_runs": runs}
            jobs_url = f"{api}/repos/{repo}/actions/runs/{run_id}/jobs?per_page=100"
            responses[jobs_url] = {
                "jobs": [records.jobs[job] for job in job_names]
            }
        opener, requested = make_opener(responses)
        errors = self.module.check_required_jobs(
            repo,
            commit,
            "main",
            "test-token",
            api,
            opener=opener,
        )
        return errors, requested

    def passing_records(self):
        module = self.module
        records = type("Records", (), {})()
        records.commit = "abc123"
        records.jobs = {
            name: {
                "name": name,
                "status": "completed",
                "conclusion": "success",
            }
            for name in ALL_JOB_NAMES
        }
        records.runs = {
            "ci.yml": [
                workflow_run(records, 10),
            ],
            "codeql.yml": [
                workflow_run(records, 20),
            ],
        }
        records.workflows = [
            (
                "ci.yml",
                10,
                ALL_CI_JOB_NAMES,
            ),
            ("codeql.yml", 20, ["Analyze Rust"]),
        ]
        return records

    def test_all_required_checks_pass(self) -> None:
        errors, requested = self.build(self.passing_records())
        self.assertEqual(errors, [])
        self.assertEqual(len(requested), 4)
        for request in requested:
            self.assertEqual(
                request.get_header("Authorization"), "Bearer test-token"
            )

    def test_failed_job_fails(self) -> None:
        records = self.passing_records()
        records.jobs["Dependency policy"] = {
            "name": "Dependency policy",
            "status": "completed",
            "conclusion": "failure",
        }
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 1)
        self.assertIn("Dependency policy", errors[0])

    def test_missing_job_fails(self) -> None:
        records = self.passing_records()
        records.workflows[0] = (
            "ci.yml",
            10,
            [
                "Format, lint and test",
                "Check x86_64-apple-darwin security crate",
                "Dependency policy",
                "Missing licence files",
                "Check SPDX SBOM coverage",
            ],
        )
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 1)
        self.assertIn("Check x86_64-pc-windows-msvc security crate", errors[0])

    def test_skipped_job_fails(self) -> None:
        records = self.passing_records()
        records.jobs["Analyze Rust"] = {
            "name": "Analyze Rust",
            "status": "completed",
            "conclusion": "skipped",
        }
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 1)
        self.assertIn("Analyze Rust", errors[0])

    def test_missing_workflow_run_fails(self) -> None:
        records = self.passing_records()
        records.runs["codeql.yml"] = []
        records.workflows = [
            ("ci.yml", 10, ALL_CI_JOB_NAMES),
            ("codeql.yml", 20, []),
        ]
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 1)
        self.assertIn("no push run of codeql.yml", errors[0])

    def test_failed_workflow_run_fails(self) -> None:
        records = self.passing_records()
        records.runs["codeql.yml"] = [
            workflow_run(records, 20, conclusion="failure")
        ]
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 1)
        self.assertIn("did not pass", errors[0])

    def test_incomplete_workflow_run_fails(self) -> None:
        records = self.passing_records()
        records.runs["ci.yml"] = [
            workflow_run(records, 10, status="in_progress", conclusion=None)
        ]
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 1)
        self.assertIn("not complete", errors[0])

    def test_pull_request_run_is_ignored(self) -> None:
        records = self.passing_records()
        pull_request = workflow_run(records, 10)
        pull_request["event"] = "pull_request"
        records.runs["ci.yml"] = [pull_request]
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 1)
        self.assertIn("no push run of ci.yml", errors[0])

    def test_other_branch_run_is_ignored(self) -> None:
        records = self.passing_records()
        other = workflow_run(records, 20)
        other["head_branch"] = "feature"
        records.runs["codeql.yml"] = [other]
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 1)
        self.assertIn("no push run of codeql.yml", errors[0])


if __name__ == "__main__":
    unittest.main()
