#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Record or check the passing main CI run for a merge commit.

The script finds the passing CI workflow run on main for the commit and writes
a JSON record with the run and job results. With --check it validates the
existing record without calling GitHub. A failed run, an incomplete run, a
failed or skipped job or a missing required job fails closed and writes no
record. This check records no approval and changes no gate status.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import tempfile
import time
import urllib.parse
import urllib.request
from pathlib import Path

sys.dont_write_bytecode = True

import main_ci_record as record_check
from github_helpers import (
    github_json,
    github_token,
    repository_slug,
    run_git,
)


def build_record(
    repo: str,
    commit: str,
    token: str,
    api_url: str,
    opener=urllib.request.urlopen,
) -> dict:
    base = api_url.rstrip("/")
    runs_url = (
        f"{base}/repos/{repo}/actions/workflows/{record_check.WORKFLOW}/runs"
        f"?head_sha={urllib.parse.quote(commit)}&per_page=100"
    )
    payload = github_json(runs_url, token, opener=opener)
    if not isinstance(payload, dict) or not isinstance(
        payload.get("workflow_runs"), list
    ):
        raise ValueError(f"unexpected response for {record_check.WORKFLOW} runs")

    matching = [
        run
        for run in payload["workflow_runs"]
        if isinstance(run, dict)
        and run.get("head_sha") == commit
        and run.get("event") == "push"
        and run.get("head_branch") == "main"
    ]
    if not matching:
        raise ValueError(
            f"no push run of {record_check.WORKFLOW} on main for commit {commit}"
        )
    matching.sort(
        key=lambda run: (str(run.get("created_at", "")), run.get("id", 0) or 0),
        reverse=True,
    )
    run = matching[0]
    if run.get("status") != "completed":
        raise ValueError(f"CI run for {commit} is not complete")
    if run.get("conclusion") != "success":
        raise ValueError(f"CI run for {commit} did not pass")

    run_id = run.get("id")
    if isinstance(run_id, bool) or not isinstance(run_id, int):
        raise ValueError(f"CI run for {commit} has no numeric id")

    jobs_url = f"{base}/repos/{repo}/actions/runs/{run_id}/jobs?per_page=100"
    jobs_payload = github_json(jobs_url, token, opener=opener)
    if not isinstance(jobs_payload, dict) or not isinstance(
        jobs_payload.get("jobs"), list
    ):
        raise ValueError(f"unexpected job response for run {run_id}")

    jobs: list[dict[str, object]] = []
    for index, job in enumerate(jobs_payload["jobs"]):
        if not isinstance(job, dict):
            raise ValueError(f"run {run_id} job {index} is not an object")
        name = job.get("name")
        if not isinstance(name, str) or not name.strip():
            raise ValueError(f"run {run_id} job {index} has no name")
        jobs.append(
            {
                "name": name.strip(),
                "status": job.get("status"),
                "conclusion": job.get("conclusion"),
            }
        )
    jobs.sort(key=lambda entry: str(entry["name"]))

    created_at = run.get("created_at")
    if not isinstance(created_at, str) or not created_at.strip():
        raise ValueError(f"CI run {run_id} has no created_at")
    run_url = run.get("html_url")
    if not isinstance(run_url, str) or not run_url.strip():
        run_url = f"https://github.com/{repo}/actions/runs/{run_id}"

    record = {
        "schema_version": record_check.SCHEMA_VERSION,
        "repository": repo,
        "workflow": record_check.WORKFLOW,
        "workflow_name": record_check.WORKFLOW_NAME,
        "run_id": run_id,
        "run_url": run_url,
        "event": run.get("event"),
        "branch": run.get("head_branch"),
        "head_sha": commit,
        "status": run.get("status"),
        "conclusion": run.get("conclusion"),
        "created_at": created_at,
        "jobs": jobs,
    }
    errors = record_check.check_record(record, commit, repo)
    if errors:
        raise ValueError("; ".join(errors))
    return record


def write_record(record: dict, path: Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    payload = json.dumps(record, indent=2, ensure_ascii=False) + "\n"
    with tempfile.NamedTemporaryFile(
        "w", encoding="utf-8", dir=path.parent, delete=False
    ) as handle:
        handle.write(payload)
        temporary = Path(handle.name)
    try:
        os.replace(temporary, path)
    except OSError:
        temporary.unlink(missing_ok=True)
        raise


WAIT_INTERVAL_SECONDS = 15
WAIT_TIMEOUT_SECONDS = 900


def wait_for_ci_run(
    repo: str,
    commit: str,
    token: str,
    api_url: str,
    timeout: int = WAIT_TIMEOUT_SECONDS,
    interval: int = WAIT_INTERVAL_SECONDS,
    opener=urllib.request.urlopen,
    clock=time.monotonic,
    sleep=time.sleep,
) -> dict:
    """Wait for a passing CI push run on main for commit and return it."""
    base = api_url.rstrip("/")
    runs_url = (
        f"{base}/repos/{repo}/actions/workflows/{record_check.WORKFLOW}/runs"
        f"?head_sha={urllib.parse.quote(commit)}&per_page=100"
    )
    deadline = clock() + timeout
    while True:
        payload = github_json(runs_url, token, opener=opener)
        if not isinstance(payload, dict) or not isinstance(
            payload.get("workflow_runs"), list
        ):
            raise ValueError(
                f"unexpected response for {record_check.WORKFLOW} runs"
            )
        matching = [
            run
            for run in payload["workflow_runs"]
            if isinstance(run, dict)
            and run.get("head_sha") == commit
            and run.get("event") == "push"
            and run.get("head_branch") == "main"
        ]
        if matching:
            matching.sort(
                key=lambda run: (
                    str(run.get("created_at", "")),
                    run.get("id", 0) or 0,
                ),
                reverse=True,
            )
            run = matching[0]
            if run.get("status") == "completed":
                if run.get("conclusion") != "success":
                    raise ValueError(
                        f"CI run for {commit} did not pass "
                        f"(conclusion: {run.get('conclusion')})"
                    )
                return run
        if clock() >= deadline:
            raise ValueError(f"timed out waiting for CI run for commit {commit}")
        sleep(interval)


def record_only_commit(
    commit: str, record_path: Path, root: Path = record_check.ROOT
) -> bool:
    """Return True when commit changes only the main CI record file."""
    line = run_git("rev-list", "--parents", "-n", "1", commit, root=root)
    parts = line.split()
    if len(parts) < 2:
        return False
    parent = parts[1]
    changed = [
        path
        for path in run_git(
            "diff", "--name-only", parent, commit, root=root
        ).splitlines()
        if path.strip()
    ]
    try:
        record_rel = record_path.resolve().relative_to(root.resolve()).as_posix()
    except ValueError:
        record_rel = record_path.as_posix()
    return bool(changed) and all(path == record_rel for path in changed)


def github_main_head(
    repo: str, token: str, api_url: str, opener=urllib.request.urlopen
) -> str:
    """Return the commit SHA of the main branch from GitHub."""
    url = f"{api_url.rstrip('/')}/repos/{repo}/git/ref/heads/main"
    data = github_json(url, token, opener=opener)
    if not isinstance(data, dict) or not isinstance(data.get("object"), dict):
        raise ValueError("unexpected response for main branch reference")
    sha = data["object"].get("sha")
    if not isinstance(sha, str) or not sha.strip():
        raise ValueError("main branch reference has no commit SHA")
    return sha.strip()


def main(
    argv: list[str] | None = None,
    opener=urllib.request.urlopen,
    sleep=time.sleep,
) -> int:
    parser = argparse.ArgumentParser(
        description=(
            "Record, verify or check the passing main CI run for a merge "
            "commit. The release readiness check reads the recorded file for "
            "the CI jobs. This check records no approval and creates no tag."
        )
    )
    parser.add_argument(
        "--commit",
        default="HEAD",
        help="merge commit to record or check (default: HEAD)",
    )
    parser.add_argument(
        "--repo",
        help="GitHub repository as OWNER/REPO (default: GITHUB_REPOSITORY or origin)",
    )
    parser.add_argument(
        "--api-url",
        default=os.environ.get("GITHUB_API_URL", "https://api.github.com"),
        help="GitHub API base URL",
    )
    parser.add_argument(
        "--record",
        default=str(record_check.DEFAULT_RECORD),
        help="path to the main CI run record file",
    )
    parser.add_argument(
        "--check",
        action="store_true",
        help="check the existing record only; do not call GitHub",
    )
    parser.add_argument(
        "--verify",
        action="store_true",
        help="verify the recorded main CI run against GitHub; do not write",
    )
    parser.add_argument(
        "--wait",
        action="store_true",
        help="wait for the CI push run on main to complete before recording",
    )
    parser.add_argument(
        "--skip-record-only",
        action="store_true",
        help="skip when the commit changes only the record file",
    )
    parser.add_argument(
        "--skip-if-not-head",
        action="store_true",
        help="skip when the commit is not the current HEAD",
    )
    parser.add_argument(
        "--require-main-head",
        action="store_true",
        help="skip when the main branch on GitHub is not the commit",
    )
    args = parser.parse_args(argv)

    try:
        commit = run_git("rev-parse", "--verify", f"{args.commit}^{{commit}}")
        repo = repository_slug(args.repo)
        record_path = Path(args.record)
        if args.check:
            errors, data = record_check.load_and_check(record_path, commit, repo)
            if errors:
                for error in errors:
                    print(f"error: {error}", file=sys.stderr)
                print("Main CI run check failed.", file=sys.stderr)
                return 1
            assert data is not None
            print(
                f"Main CI run check passed for commit {commit}: run "
                f"{data['run_id']} ({data['conclusion']}); "
                f"{len(data['jobs'])} jobs passed."
            )
            return 0

        if args.skip_if_not_head:
            head = run_git("rev-parse", "--verify", "HEAD^{commit}")
            if commit != head:
                print(
                    f"Main CI run record skipped for commit {commit}: "
                    f"HEAD is {head}."
                )
                return 0
        if args.skip_record_only and record_only_commit(commit, record_path):
            print(
                f"Main CI run record skipped for commit {commit}: "
                f"the commit changes only {record_check.display(record_path)}."
            )
            return 0

        token = github_token()
        if args.verify:
            errors = record_check.verify_record_against_github(
                record_path, repo, commit, token, args.api_url, opener=opener
            )
            if errors:
                for error in errors:
                    print(f"error: {error}", file=sys.stderr)
                print("Main CI run verification failed.", file=sys.stderr)
                return 1
            data = record_check.load_record(record_path)
            print(
                f"Main CI run verification passed for commit {commit}: run "
                f"{data['run_id']} ({data['conclusion']}) matches GitHub; "
                f"{len(data['jobs'])} jobs passed."
            )
            return 0

        if args.wait:
            wait_for_ci_run(
                repo, commit, token, args.api_url, opener=opener, sleep=sleep
            )
        if args.require_main_head:
            main_sha = github_main_head(repo, token, args.api_url, opener=opener)
            if main_sha != commit:
                print(
                    f"Main CI run record skipped for commit {commit}: "
                    f"main is at {main_sha}."
                )
                return 0
        record = build_record(repo, commit, token, args.api_url, opener=opener)
        write_record(record, record_path)
        errors = record_check.verify_record_against_github(
            record_path, repo, commit, token, args.api_url, opener=opener
        )
        if errors:
            for error in errors:
                print(f"error: {error}", file=sys.stderr)
            print("Main CI run verification failed.", file=sys.stderr)
            return 1
    except (OSError, ValueError) as error:
        print(f"Main CI run check failed: {error}", file=sys.stderr)
        return 1

    print(
        f"Main CI run recorded for commit {commit}: run {record['run_id']} "
        f"({record['conclusion']}); {len(record['jobs'])} jobs passed; "
        f"record {record_check.display(record_path)}; verified against GitHub."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
