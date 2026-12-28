#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Tests for the main CI run record and check."""

from __future__ import annotations

import importlib.util
import io
import json
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "check-main-ci-run.py"

sys.dont_write_bytecode = True


def load_script():
    spec = importlib.util.spec_from_file_location("check_main_ci_run", SCRIPT)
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


ALL_JOB_NAMES = [
    "Format, lint and test",
    "Check x86_64-apple-darwin security crate",
    "Check x86_64-pc-windows-msvc security crate",
    "Dependency policy",
    "Missing licence files",
    "Check SPDX SBOM coverage",
    "Rust 1.94.0 minimum version",
    "Security audit",
    "Workflow lint and policy",
    "Documentation links",
]


def make_record(commit="abc123", repo="owner/repo", **overrides):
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
            for name in ALL_JOB_NAMES
        ],
    }
    record.update(overrides)
    return record


class RecordValidationTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.module = load_script()
        cls.record_check = cls.module.record_check

    def test_valid_record_passes(self) -> None:
        errors = self.record_check.check_record(make_record(), "abc123", "owner/repo")
        self.assertEqual(errors, [])

    def test_commit_mismatch_fails(self) -> None:
        errors = self.record_check.check_record(make_record(), "other", "owner/repo")
        self.assertTrue(any("commit is" in error for error in errors))

    def test_repository_mismatch_fails(self) -> None:
        errors = self.record_check.check_record(
            make_record(repo="other/repo"), "abc123", "owner/repo"
        )
        self.assertTrue(any("repository is" in error for error in errors))

    def test_failed_run_fails(self) -> None:
        errors = self.record_check.check_record(
            make_record(conclusion="failure"), "abc123", "owner/repo"
        )
        self.assertTrue(any("run conclusion" in error for error in errors))

    def test_incomplete_run_fails(self) -> None:
        errors = self.record_check.check_record(
            make_record(status="in_progress"), "abc123", "owner/repo"
        )
        self.assertTrue(any("run status" in error for error in errors))

    def test_failed_job_fails(self) -> None:
        record = make_record()
        record["jobs"][0]["conclusion"] = "failure"
        errors = self.record_check.check_record(record, "abc123", "owner/repo")
        self.assertTrue(any("did not pass" in error for error in errors))

    def test_skipped_job_fails(self) -> None:
        record = make_record()
        record["jobs"][1]["conclusion"] = "skipped"
        errors = self.record_check.check_record(record, "abc123", "owner/repo")
        self.assertTrue(any("did not pass" in error for error in errors))

    def test_missing_required_job_fails(self) -> None:
        record = make_record()
        record["jobs"] = [
            job for job in record["jobs"] if job["name"] != "Dependency policy"
        ]
        errors = self.record_check.check_record(record, "abc123", "owner/repo")
        self.assertTrue(
            any("required job 'Dependency policy' is missing" in error for error in errors)
        )

    def test_duplicate_job_fails(self) -> None:
        record = make_record()
        record["jobs"].append(dict(record["jobs"][0]))
        errors = self.record_check.check_record(record, "abc123", "owner/repo")
        self.assertTrue(any("duplicate job" in error for error in errors))

    def test_invalid_record_fails(self) -> None:
        for record in ([], {"schema_version": 1}, make_record(run_id="42")):
            with self.subTest(record=record):
                errors = self.record_check.check_record(
                    record, "abc123", "owner/repo"
                )
                self.assertTrue(errors)

    def test_load_and_check_reports_bad_file(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            missing = root / "missing.json"
            errors, data = self.record_check.load_and_check(
                missing, "abc123", "owner/repo"
            )
            self.assertEqual(data, None)
            self.assertTrue(errors)
            bad = root / "bad.json"
            bad.write_text("not json", encoding="utf-8")
            errors, data = self.record_check.load_and_check(
                bad, "abc123", "owner/repo"
            )
            self.assertEqual(data, None)
            self.assertTrue(errors)


class BuildRecordTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.module = load_script()

    def api_responses(self, run, jobs):
        api = "https://api.example"
        repo = "owner/repo"
        commit = "abc123"
        runs_url = (
            f"{api}/repos/{repo}/actions/workflows/ci.yml/runs"
            f"?head_sha={commit}&per_page=100"
        )
        run_id = run.get("id", 42)
        jobs_url = f"{api}/repos/{repo}/actions/runs/{run_id}/jobs?per_page=100"
        return {runs_url: {"workflow_runs": [run]}, jobs_url: {"jobs": jobs}}

    def passing_run(self, **overrides):
        run = {
            "id": 42,
            "name": "CI",
            "head_sha": "abc123",
            "event": "push",
            "head_branch": "main",
            "status": "completed",
            "conclusion": "success",
            "created_at": "2026-12-28T10:04:49Z",
            "html_url": "https://github.com/owner/repo/actions/runs/42",
        }
        run.update(overrides)
        return run

    def passing_jobs(self):
        return [
            {"name": name, "status": "completed", "conclusion": "success"}
            for name in ALL_JOB_NAMES
        ]

    def build(self, run, jobs):
        opener, requested = make_opener(self.api_responses(run, jobs))
        record = self.module.build_record(
            "owner/repo",
            "abc123",
            "test-token",
            "https://api.example",
            opener=opener,
        )
        return record, requested

    def test_build_record_fetches_run_and_jobs(self) -> None:
        record, requested = self.build(self.passing_run(), self.passing_jobs())
        self.assertEqual(len(requested), 2)
        for request in requested:
            self.assertEqual(
                request.get_header("Authorization"), "Bearer test-token"
            )
        self.assertEqual(record["run_id"], 42)
        self.assertEqual(record["head_sha"], "abc123")
        self.assertEqual(record["conclusion"], "success")
        self.assertEqual(
            [job["name"] for job in record["jobs"]], sorted(ALL_JOB_NAMES)
        )
        self.assertEqual(
            self.module.record_check.check_record(record, "abc123", "owner/repo"), []
        )

    def test_pull_request_run_is_not_recorded(self) -> None:
        with self.assertRaises(ValueError) as caught:
            self.build(self.passing_run(event="pull_request"), self.passing_jobs())
        self.assertIn("no push run", str(caught.exception))

    def test_other_branch_run_is_not_recorded(self) -> None:
        with self.assertRaises(ValueError) as caught:
            self.build(self.passing_run(head_branch="feature"), self.passing_jobs())
        self.assertIn("no push run", str(caught.exception))

    def test_failed_run_is_not_recorded(self) -> None:
        with self.assertRaises(ValueError) as caught:
            self.build(self.passing_run(conclusion="failure"), self.passing_jobs())
        self.assertIn("did not pass", str(caught.exception))

    def test_incomplete_run_is_not_recorded(self) -> None:
        with self.assertRaises(ValueError) as caught:
            self.build(
                self.passing_run(status="in_progress", conclusion=None),
                self.passing_jobs(),
            )
        self.assertIn("not complete", str(caught.exception))

    def test_failed_job_is_not_recorded(self) -> None:
        jobs = self.passing_jobs()
        jobs[0]["conclusion"] = "failure"
        with self.assertRaises(ValueError):
            self.build(self.passing_run(), jobs)

    def test_missing_required_job_is_not_recorded(self) -> None:
        jobs = [
            job for job in self.passing_jobs() if job["name"] != "Check SPDX SBOM coverage"
        ]
        with self.assertRaises(ValueError):
            self.build(self.passing_run(), jobs)


class CommandTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.module = load_script()
        cls.record_check = cls.module.record_check

    def test_check_mode_passes_and_fails(self) -> None:
        commit = self.module.run_git("rev-parse", "HEAD")
        with tempfile.TemporaryDirectory() as raw:
            path = Path(raw) / "main-ci-run.json"
            self.module.write_record(make_record(commit=commit), path)
            stdout = io.StringIO()
            with redirect_stdout(stdout):
                code = self.module.main(
                    [
                        "--check",
                        "--commit",
                        commit,
                        "--repo",
                        "owner/repo",
                        "--record",
                        str(path),
                    ]
                )
            self.assertEqual(code, 0)
            self.assertIn("Main CI run check passed", stdout.getvalue())

            record = make_record(commit=commit)
            record["jobs"][0]["conclusion"] = "failure"
            path.write_text(json.dumps(record), encoding="utf-8")
            stderr = io.StringIO()
            with redirect_stderr(stderr):
                code = self.module.main(
                    [
                        "--check",
                        "--commit",
                        commit,
                        "--repo",
                        "owner/repo",
                        "--record",
                        str(path),
                    ]
                )
            self.assertEqual(code, 1)
            self.assertIn("Main CI run check failed", stderr.getvalue())

    def test_check_mode_missing_file_fails(self) -> None:
        commit = self.module.run_git("rev-parse", "HEAD")
        with tempfile.TemporaryDirectory() as raw:
            path = Path(raw) / "missing.json"
            stderr = io.StringIO()
            with redirect_stderr(stderr):
                code = self.module.main(
                    [
                        "--check",
                        "--commit",
                        commit,
                        "--repo",
                        "owner/repo",
                        "--record",
                        str(path),
                    ]
                )
            self.assertEqual(code, 1)
            self.assertIn("could not read", stderr.getvalue())


if __name__ == "__main__":
    unittest.main()
