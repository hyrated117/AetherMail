#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Tests for the main CI run record and check."""

from __future__ import annotations

import importlib.util
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
from unittest import mock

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


def git(root: Path, *args: str) -> str:
    env = dict(os.environ)
    env.update(
        {
            "GIT_AUTHOR_NAME": "Test",
            "GIT_AUTHOR_EMAIL": "test@example.com",
            "GIT_COMMITTER_NAME": "Test",
            "GIT_COMMITTER_EMAIL": "test@example.com",
            "GIT_CONFIG_GLOBAL": os.devnull,
            "GIT_CONFIG_NOSYSTEM": "1",
        }
    )
    result = subprocess.run(
        ["git", *args],
        cwd=root,
        text=True,
        capture_output=True,
        env=env,
    )
    if result.returncode != 0:
        raise AssertionError(f"git {' '.join(args)} failed: {result.stderr}")
    return result.stdout.strip()


class AutomationTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.module = load_script()

    def test_record_only_commit_detection(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            root = Path(raw)
            git(root, "init", "-q", "-b", "main")
            (root / "a.txt").write_text("a", encoding="utf-8")
            git(root, "add", "a.txt")
            git(root, "commit", "-q", "-m", "first")
            first = git(root, "rev-parse", "HEAD")
            record = root / "docs" / "release-evidence" / "main-ci-run.json"
            record.parent.mkdir(parents=True)
            record.write_text("{}", encoding="utf-8")
            git(root, "add", ".")
            git(root, "commit", "-q", "-m", "record")
            record_only = git(root, "rev-parse", "HEAD")
            (root / "a.txt").write_text("b", encoding="utf-8")
            record.write_text('{"x": 1}', encoding="utf-8")
            git(root, "add", ".")
            git(root, "commit", "-q", "-m", "code and record")
            mixed = git(root, "rev-parse", "HEAD")

            self.assertFalse(
                self.module.record_only_commit(first, record, root)
            )
            self.assertTrue(
                self.module.record_only_commit(record_only, record, root)
            )
            self.assertFalse(
                self.module.record_only_commit(mixed, record, root)
            )

    def test_wait_for_ci_run_polls_until_success(self) -> None:
        api = "https://api.example"
        repo = "owner/repo"
        commit = "abc123"
        url = (
            f"{api}/repos/{repo}/actions/workflows/ci.yml/runs"
            f"?head_sha={commit}&per_page=100"
        )
        pending = {
            "id": 7,
            "head_sha": commit,
            "event": "push",
            "head_branch": "main",
            "status": "in_progress",
            "conclusion": None,
            "created_at": "2026-12-28T10:00:00Z",
        }
        done = dict(pending, status="completed", conclusion="success")
        sequence = [{"workflow_runs": [pending]}, {"workflow_runs": [done]}]
        calls = []

        def opener(request, timeout=30):
            calls.append(request.full_url)
            index = min(len(calls) - 1, 1)
            return FakeResponse(json.dumps(sequence[index]).encode())

        sleeps = []
        run = self.module.wait_for_ci_run(
            repo,
            commit,
            "test-token",
            api,
            opener=opener,
            sleep=sleeps.append,
            clock=lambda: len(sleeps),
            timeout=5,
            interval=1,
        )
        self.assertEqual(run["id"], 7)
        self.assertEqual(calls, [url, url])
        self.assertEqual(sleeps, [1])

    def test_wait_for_ci_run_failure_raises(self) -> None:
        api = "https://api.example"
        url = (
            f"{api}/repos/owner/repo/actions/workflows/ci.yml/runs"
            "?head_sha=abc123&per_page=100"
        )
        failed = {
            "id": 7,
            "head_sha": "abc123",
            "event": "push",
            "head_branch": "main",
            "status": "completed",
            "conclusion": "failure",
            "created_at": "2026-12-28T10:00:00Z",
        }
        opener, _ = make_opener({url: {"workflow_runs": [failed]}})
        with self.assertRaises(ValueError) as caught:
            self.module.wait_for_ci_run(
                "owner/repo", "abc123", "test-token", api, opener=opener
            )
        self.assertIn("did not pass", str(caught.exception))

    def test_wait_for_ci_run_timeout_raises(self) -> None:
        api = "https://api.example"
        url = (
            f"{api}/repos/owner/repo/actions/workflows/ci.yml/runs"
            "?head_sha=abc123&per_page=100"
        )
        opener, _ = make_opener({url: {"workflow_runs": []}})
        sleeps = []
        with self.assertRaises(ValueError) as caught:
            self.module.wait_for_ci_run(
                "owner/repo",
                "abc123",
                "test-token",
                api,
                opener=opener,
                sleep=sleeps.append,
                clock=lambda: len(sleeps),
                timeout=2,
                interval=1,
            )
        self.assertIn("timed out", str(caught.exception))

    def test_github_main_head_reads_sha(self) -> None:
        api = "https://api.example"
        url = f"{api}/repos/owner/repo/git/ref/heads/main"
        opener, _ = make_opener({url: {"object": {"sha": "abc123"}}})
        self.assertEqual(
            self.module.github_main_head(
                "owner/repo", "test-token", api, opener=opener
            ),
            "abc123",
        )

    def verify_responses(self, commit: str, conclusion: str = "success"):
        api = "https://api.example"
        repo = "owner/repo"
        run = {
            "id": 42,
            "head_sha": commit,
            "name": "CI",
            "event": "push",
            "head_branch": "main",
            "status": "completed",
            "conclusion": conclusion,
        }
        jobs = [
            {"name": name, "status": "completed", "conclusion": "success"}
            for name in ALL_JOB_NAMES
        ]
        responses = {
            f"{api}/repos/{repo}/actions/runs/42": run,
            f"{api}/repos/{repo}/actions/runs/42/jobs?per_page=100": {
                "jobs": jobs
            },
        }
        return api, repo, jobs, responses

    def test_verify_mode_passes_and_fails(self) -> None:
        commit = self.module.run_git("rev-parse", "HEAD")
        api, repo, jobs, passing = self.verify_responses(commit)
        with tempfile.TemporaryDirectory() as raw:
            path = Path(raw) / "main-ci-run.json"
            record = make_record(commit=commit, repo=repo)
            record["jobs"] = jobs
            path.write_text(json.dumps(record), encoding="utf-8")

            opener, _ = make_opener(passing)
            stdout = io.StringIO()
            with mock.patch.dict(os.environ, {"GITHUB_TOKEN": "test-token"}):
                with redirect_stdout(stdout):
                    code = self.module.main(
                        [
                            "--verify",
                            "--commit",
                            commit,
                            "--repo",
                            repo,
                            "--api-url",
                            api,
                            "--record",
                            str(path),
                        ],
                        opener=opener,
                    )
            self.assertEqual(code, 0)
            self.assertIn("verification passed", stdout.getvalue())
            self.assertIn("matches GitHub", stdout.getvalue())

            api, repo, jobs, failing = self.verify_responses(commit, "failure")
            opener, _ = make_opener(failing)
            stderr = io.StringIO()
            with mock.patch.dict(os.environ, {"GITHUB_TOKEN": "test-token"}):
                with redirect_stderr(stderr):
                    code = self.module.main(
                        [
                            "--verify",
                            "--commit",
                            commit,
                            "--repo",
                            repo,
                            "--api-url",
                            api,
                            "--record",
                            str(path),
                        ],
                        opener=opener,
                    )
            self.assertEqual(code, 1)
            self.assertIn("verification failed", stderr.getvalue())

    def test_skip_record_only_exits_without_changes(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            path = Path(raw) / "main-ci-run.json"
            path.write_text("{}", encoding="utf-8")
            stdout = io.StringIO()
            with mock.patch.object(
                self.module, "run_git", return_value="abc123"
            ):
                with mock.patch.object(
                    self.module, "record_only_commit", return_value=True
                ) as skip:
                    with redirect_stdout(stdout):
                        code = self.module.main(
                            [
                                "--commit",
                                "abc123",
                                "--repo",
                                "owner/repo",
                                "--record",
                                str(path),
                                "--skip-record-only",
                            ]
                        )
            self.assertEqual(code, 0)
            self.assertIn("skipped", stdout.getvalue())
            skip.assert_called_once()

    def test_skip_if_not_head_exits_without_changes(self) -> None:
        def fake_run_git(*args, **kwargs):
            if args == ("rev-parse", "--verify", "HEAD^{commit}"):
                return "headsha"
            return "abc123"

        with tempfile.TemporaryDirectory() as raw:
            path = Path(raw) / "main-ci-run.json"
            path.write_text("{}", encoding="utf-8")
            stdout = io.StringIO()
            with mock.patch.object(
                self.module, "run_git", side_effect=fake_run_git
            ):
                with redirect_stdout(stdout):
                    code = self.module.main(
                        [
                            "--commit",
                            "abc123",
                            "--repo",
                            "owner/repo",
                            "--record",
                            str(path),
                            "--skip-if-not-head",
                        ]
                    )
            self.assertEqual(code, 0)
            self.assertIn("skipped", stdout.getvalue())


if __name__ == "__main__":
    unittest.main()
