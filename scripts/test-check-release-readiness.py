#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Tests for the pre-tag release readiness check."""

from __future__ import annotations

import importlib.util
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
import urllib.error
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "check-release-readiness.py"

sys.dont_write_bytecode = True

from github_helpers import slug_from_remote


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
    def test_remote_urls(self) -> None:
        cases = {
            "https://github.com/owner/repo.git": "owner/repo",
            "https://github.com/owner/repo": "owner/repo",
            "git@github.com:owner/repo.git": "owner/repo",
            "ssh://git@github.com/owner/repo.git": "owner/repo",
        }
        for remote, expected in cases.items():
            with self.subTest(remote=remote):
                self.assertEqual(slug_from_remote(remote), expected)

    def test_unknown_remote_rejected(self) -> None:
        with self.assertRaises(ValueError):
            slug_from_remote("/local/path/repo")


def check_run(commit="abc123", **overrides):
    run = {
        "id": 99,
        "name": "Analyze Rust",
        "head_sha": commit,
        "status": "completed",
        "conclusion": "success",
        "app": {"slug": "github-actions"},
        "details_url": "https://github.com/owner/repo/actions/runs/20/job/99",
    }
    run.update(overrides)
    return run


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
        records.check_runs = [check_run(records.commit)]
        records.github_run = github_ci_run(records.commit)
        records.github_jobs = github_ci_jobs()
        return records

    def build(self, records):
        api = "https://api.example"
        repo = "owner/repo"
        responses = {
            f"{api}/repos/{repo}/commits/{records.commit}/check-runs"
            "?check_name=Analyze+Rust&filter=latest&per_page=100": {
                "total_count": len(records.check_runs),
                "check_runs": records.check_runs,
            },
            f"{api}/repos/{repo}/actions/runs/42": records.github_run,
            f"{api}/repos/{repo}/actions/runs/42/jobs?per_page=100": {
                "jobs": records.github_jobs
            },
        }
        opener, requested = make_opener(responses)
        errors = self.module.check_required_checks(
            repo,
            records.commit,
            "test-token",
            api,
            self.record_path,
            opener=opener,
        )
        return errors, requested

    def test_all_required_checks_pass(self) -> None:
        errors, requested = self.build(self.passing_records())
        self.assertEqual(errors, [])
        self.assertEqual(len(requested), 3)
        for request in requested:
            self.assertNotIn("/actions/workflows/", request.full_url)
            self.assertEqual(
                request.get_header("Authorization"), "Bearer test-token"
            )
        self.assertTrue(
            any(
                "/commits/abc123/check-runs" in request.full_url
                for request in requested
            )
        )

    def test_failed_check_run_fails(self) -> None:
        records = self.passing_records()
        records.check_runs[0]["conclusion"] = "failure"
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 1)
        self.assertIn("Analyze Rust", errors[0])
        self.assertIn("did not pass", errors[0])

    def test_skipped_check_run_fails(self) -> None:
        records = self.passing_records()
        records.check_runs[0]["conclusion"] = "skipped"
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 1)
        self.assertIn("did not pass", errors[0])

    def test_incomplete_check_run_fails(self) -> None:
        records = self.passing_records()
        records.check_runs[0]["status"] = "in_progress"
        records.check_runs[0]["conclusion"] = None
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 1)
        self.assertIn("not complete", errors[0])

    def test_missing_check_run_fails(self) -> None:
        records = self.passing_records()
        records.check_runs = []
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 1)
        self.assertIn("no check run found", errors[0])

    def test_wrong_name_check_run_fails(self) -> None:
        records = self.passing_records()
        records.check_runs[0]["name"] = "Other"
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 1)
        self.assertIn("no check run found", errors[0])

    def test_multiple_check_runs_fail(self) -> None:
        records = self.passing_records()
        records.check_runs.append(check_run(records.commit, id=100))
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 1)
        self.assertIn("expected one check run", errors[0])

    def test_check_run_commit_mismatch_fails(self) -> None:
        records = self.passing_records()
        records.check_runs[0]["head_sha"] = "other"
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 1)
        self.assertIn("commit is", errors[0])

    def test_check_run_wrong_app_fails(self) -> None:
        records = self.passing_records()
        records.check_runs[0]["app"] = {"slug": "other"}
        errors, _ = self.build(records)
        self.assertEqual(len(errors), 1)
        self.assertIn("app is", errors[0])

    def test_check_run_api_error_fails(self) -> None:
        records = self.passing_records()
        api = "https://api.example"
        repo = "owner/repo"
        check_url = (
            f"{api}/repos/{repo}/commits/{records.commit}/check-runs"
            "?check_name=Analyze+Rust&filter=latest&per_page=100"
        )
        responses = {
            f"{api}/repos/{repo}/actions/runs/42": records.github_run,
            f"{api}/repos/{repo}/actions/runs/42/jobs?per_page=100": {
                "jobs": records.github_jobs
            },
        }

        def opener(request, timeout=30):
            if request.full_url == check_url:
                raise urllib.error.HTTPError(
                    request.full_url, 500, "server error", None, None
                )
            return FakeResponse(json.dumps(responses[request.full_url]).encode())

        errors = self.module.check_required_checks(
            repo,
            records.commit,
            "test-token",
            api,
            self.record_path,
            opener=opener,
        )
        self.assertEqual(len(errors), 1)
        self.assertIn("GitHub API request failed", errors[0])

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


class TagTargetTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.module = load_script()

    def setUp(self) -> None:
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        git(self.root, "init", "-q", "-b", "main")
        self.first = self.commit("first")
        self.recorded = self.commit("recorded")
        self.later = self.commit("later")

    def commit(self, name: str) -> str:
        (self.root / f"{name}.txt").write_text(name, encoding="utf-8")
        git(self.root, "add", f"{name}.txt")
        git(self.root, "commit", "-q", "-m", name)
        return git(self.root, "rev-parse", "HEAD")

    def test_default_tag_target_is_recorded_commit(self) -> None:
        target = self.module.check_tag_target(
            self.recorded, "", "v0.1.0", root=self.root
        )
        self.assertEqual(target, self.recorded)

    def test_explicit_commit_must_match_recorded_commit(self) -> None:
        target = self.module.check_tag_target(
            self.recorded, self.recorded, "v0.1.0", root=self.root
        )
        self.assertEqual(target, self.recorded)
        with self.assertRaises(ValueError) as caught:
            self.module.check_tag_target(
                self.recorded, self.later, "v0.1.0", root=self.root
            )
        self.assertIn("not the recorded commit", str(caught.exception))

    def test_existing_tag_on_recorded_commit_passes(self) -> None:
        git(self.root, "tag", "v0.1.0", self.recorded)
        target = self.module.check_tag_target(
            self.recorded, "", "v0.1.0", root=self.root
        )
        self.assertEqual(target, self.recorded)

    def test_existing_tag_on_record_commit_fails(self) -> None:
        git(self.root, "tag", "v0.1.0", self.later)
        with self.assertRaises(ValueError) as caught:
            self.module.check_tag_target(
                self.recorded, "", "v0.1.0", root=self.root
            )
        self.assertIn("points to", str(caught.exception))
        self.assertIn("not the recorded commit", str(caught.exception))

    def test_record_in_same_or_later_commit_passes(self) -> None:
        self.module.check_record_in_later_commit(
            self.recorded, self.later, root=self.root
        )
        self.module.check_record_in_later_commit(
            self.recorded, self.recorded, root=self.root
        )

    def test_record_in_earlier_commit_fails(self) -> None:
        with self.assertRaises(ValueError) as caught:
            self.module.check_record_in_later_commit(
                self.later, self.recorded, root=self.root
            )
        self.assertIn("not an ancestor", str(caught.exception))

    def test_record_on_unrelated_history_fails(self) -> None:
        git(self.root, "checkout", "-q", "-b", "other", self.first)
        other = self.commit("other")
        with self.assertRaises(ValueError) as caught:
            self.module.check_record_in_later_commit(
                self.later, other, root=self.root
            )
        self.assertIn("not an ancestor", str(caught.exception))


class RecordedCommitTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.module = load_script()

    def test_reads_recorded_commit(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            path = Path(raw) / "main-ci-run.json"
            path.write_text(
                json.dumps(main_ci_record(commit="abc123")), encoding="utf-8"
            )
            self.assertEqual(
                self.module.recorded_commit_from_record(path), "abc123"
            )

    def test_missing_record_file_fails(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            path = Path(raw) / "missing.json"
            with self.assertRaises(ValueError) as caught:
                self.module.recorded_commit_from_record(path)
            self.assertIn("could not read", str(caught.exception))

    def test_record_without_head_sha_fails(self) -> None:
        with tempfile.TemporaryDirectory() as raw:
            path = Path(raw) / "main-ci-run.json"
            record = main_ci_record()
            record.pop("head_sha")
            path.write_text(json.dumps(record), encoding="utf-8")
            with self.assertRaises(ValueError) as caught:
                self.module.recorded_commit_from_record(path)
            self.assertIn("head_sha", str(caught.exception))


if __name__ == "__main__":
    unittest.main()
