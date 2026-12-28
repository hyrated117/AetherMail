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
import urllib.error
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
            (root / "crates" / "app").mkdir(parents=True)
            (root / "Cargo.toml").write_text(
                '[workspace.package]\nversion = "0.2.0"\n', encoding="utf-8"
            )
            (root / "crates" / "app" / "Cargo.toml").write_text(
                '[package]\nname = "aethermail-app"\n'
                "version.workspace = true\n",
                encoding="utf-8",
            )
            self.assertEqual(module.load_app_version(root), "0.2.0")

    def test_app_version_uses_literal_version(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            (root / "crates" / "app").mkdir(parents=True)
            (root / "Cargo.toml").write_text(
                '[workspace.package]\nversion = "0.2.0"\n', encoding="utf-8"
            )
            (root / "crates" / "app" / "Cargo.toml").write_text(
                '[package]\nname = "aethermail-app"\nversion = "0.3.0"\n',
                encoding="utf-8",
            )
            self.assertEqual(module.load_app_version(root), "0.3.0")

    def test_lockfile_version_must_match(self) -> None:
        module = self.module
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            (root / "Cargo.lock").write_text(
                '[[package]]\nname = "aethermail-app"\nversion = "0.1.0"\n',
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


def main_ci_record(commit="abc123", repo="owner/repo", **overrides):
    record = {
        "schema_version": 1,
        "repository": repo,
        "workflow": "ci.yml",
        "workflow_name": "CI",
        "run_id": 42,
        "run_url": f"https://github.com/{repo}/actions/runs/42",
        "event": "push",
        "branch": "main",
        "head_sha": commit,
        "status": "completed",
        "conclusion": "success",
        "created_at": "2026-12-28T10:04:49Z",
        "jobs": [
            {
                "name": name,
                "status": "completed",
                "conclusion": "success",
            }
            for name in ALL_CI_JOB_NAMES
        ],
    }
    record.update(overrides)
    return record


def github_ci_run(commit="abc123", **overrides):
    run = {
        "id": 42,
        "head_sha": commit,
        "name": "CI",
        "event": "push",
        "head_branch": "main",
        "status": "completed",
        "conclusion": "success",
    }
    run.update(overrides)
    return run


def github_ci_jobs():
    return [
        {"name": name, "status": "completed", "conclusion": "success"}
        for name in ALL_CI_JOB_NAMES
    ]


class RequiredChecksTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.module = load_script()

    def setUp(self) -> None:
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.record_path = Path(temp.name) / "main-ci-run.json"
        self.write_record()

    def write_record(self, **overrides) -> None:
        self.record_path.write_text(
            json.dumps(main_ci_record(**overrides)), encoding="utf-8"
        )

    def passing_records(self):
        records = type("Records", (), {})()
        records.commit = "abc123"
        records.jobs = {
            "Analyze Rust": {
                "name": "Analyze Rust",
                "status": "completed",
                "conclusion": "success",
            }
        }
        records.runs = {"codeql.yml": [workflow_run(records, 20)]}
        records.github_run = github_ci_run(records.commit)
        records.github_jobs = github_ci_jobs()
        return records

    def build(self, records):
        api = "https://api.example"
        repo = "owner/repo"
        responses = {
            f"{api}/repos/{repo}/actions/workflows/codeql.yml/runs"
            f"?head_sha={records.commit}&per_page=100": {
                "workflow_runs": records.runs.get("codeql.yml", [])
            },
            f"{api}/repos/{repo}/actions/runs/20/jobs?per_page=100": {
                "jobs": list(records.jobs.values())
            },
            f"{api}/repos/{repo}/actions/runs/42": records.github_run,
            f"{api}/repos/{repo}/actions/runs/42/jobs?per_page=100": {
                "jobs": records.github_jobs
            },
        }
        opener, requested = make_opener(responses)
        errors = self.module.check_required_jobs(
            repo,
            records.commit,
            "main",
            "test-token",
            api,
            self.record_path,
            opener=opener,
        )
        return errors, requested

    def test_all_required_checks_pass(self) -> None:
        errors, requested = self.build(self.passing_records())
        self.assertEqual(errors, [])
        self.assertEqual(len(requested), 4)
        for request in requested:
            self.assertNotIn("/workflows/ci.yml/runs", request.full_url)
            self.assertEqual(
                request.get_header("Authorization"), "Bearer test-token"
            )

    def test_failed_job_fails(self) -> None:
        records = self.passing_records()
        records.jobs["Analyze Rust"]["conclusion"] = "failure"
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 1)
        self.assertIn("Analyze Rust", errors[0])

    def test_missing_job_fails(self) -> None:
        records = self.passing_records()
        records.jobs = {}
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 1)
        self.assertIn("Analyze Rust", errors[0])

    def test_skipped_job_fails(self) -> None:
        records = self.passing_records()
        records.jobs["Analyze Rust"]["conclusion"] = "skipped"
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 1)
        self.assertIn("Analyze Rust", errors[0])

    def test_missing_workflow_run_fails(self) -> None:
        records = self.passing_records()
        records.runs["codeql.yml"] = []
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
        records.runs["codeql.yml"] = [
            workflow_run(records, 20, status="in_progress", conclusion=None)
        ]
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 1)
        self.assertIn("not complete", errors[0])

    def test_pull_request_run_is_ignored(self) -> None:
        records = self.passing_records()
        pull_request = workflow_run(records, 20)
        pull_request["event"] = "pull_request"
        records.runs["codeql.yml"] = [pull_request]
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 1)
        self.assertIn("no push run of codeql.yml", errors[0])

    def test_other_branch_run_is_ignored(self) -> None:
        records = self.passing_records()
        other = workflow_run(records, 20)
        other["head_branch"] = "feature"
        records.runs["codeql.yml"] = [other]
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 1)
        self.assertIn("no push run of codeql.yml", errors[0])

    def test_record_commit_mismatch_fails(self) -> None:
        self.write_record(commit="other")
        errors, _ = self.build(self.passing_records())
        self.assertEqual(len(errors), 1)
        self.assertIn("main CI record: commit is", errors[0])

    def test_record_failed_job_fails(self) -> None:
        record = main_ci_record()
        record["jobs"][0]["conclusion"] = "failure"
        self.record_path.write_text(json.dumps(record), encoding="utf-8")
        errors, _ = self.build(self.passing_records())
        self.assertEqual(len(errors), 1)
        self.assertIn("main CI record: job", errors[0])

    def test_missing_record_file_fails(self) -> None:
        self.record_path.unlink()
        errors, _ = self.build(self.passing_records())
        self.assertEqual(len(errors), 1)
        self.assertIn("main CI record: could not read", errors[0])

    def test_github_run_failure_fails(self) -> None:
        records = self.passing_records()
        records.github_run = github_ci_run(conclusion="failure")
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 1)
        self.assertIn("main CI run 42 on GitHub: run did not pass", errors[0])

    def test_github_run_commit_mismatch_fails(self) -> None:
        records = self.passing_records()
        records.github_run = github_ci_run(commit="other")
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 1)
        self.assertIn("main CI run 42 on GitHub: commit is", errors[0])

    def test_github_job_failure_fails(self) -> None:
        records = self.passing_records()
        records.github_jobs[0]["conclusion"] = "failure"
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 2)
        self.assertIn("main CI run 42 on GitHub: job", errors[0])
        self.assertIn("jobs do not match the recorded job list", errors[1])

    def test_github_missing_job_fails(self) -> None:
        records = self.passing_records()
        records.github_jobs.pop()
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 2)
        self.assertTrue(
            any("required job" in error and "is missing" in error for error in errors)
        )
        self.assertIn("jobs do not match the recorded job list", errors[-1])

    def test_github_api_error_fails(self) -> None:
        def failing_opener(request, timeout=0):
            raise urllib.error.HTTPError(
                request.full_url, 500, "server error", None, None
            )

        errors = self.module.check_recorded_ci_run(
            self.record_path,
            "owner/repo",
            "abc123",
            "test-token",
            "https://api.example",
            opener=failing_opener,
        )
        self.assertEqual(len(errors), 1)
        self.assertIn("main CI run 42 on GitHub: GitHub API request failed", errors[0])


if __name__ == "__main__":
    unittest.main()
