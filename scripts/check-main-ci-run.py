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
import re
import subprocess
import sys
import tempfile
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

sys.dont_write_bytecode = True

import main_ci_record as record_check

ROOT = Path(__file__).resolve().parent.parent
SLUG_RE = re.compile(r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$")


def run_git(*args: str) -> str:
    try:
        return subprocess.check_output(
            ["git", *args], cwd=ROOT, text=True, stderr=subprocess.PIPE
        ).strip()
    except FileNotFoundError as error:
        raise ValueError("git is not installed") from error
    except subprocess.CalledProcessError as error:
        detail = (error.stderr or "").strip()
        message = f"git {' '.join(args)} failed"
        if detail:
            message += f": {detail}"
        raise ValueError(message) from error


def validate_slug(slug: str) -> str:
    if not SLUG_RE.fullmatch(slug):
        raise ValueError(f"repository {slug!r} is not in the form OWNER/REPO")
    return slug


def slug_from_remote(remote: str) -> str:
    patterns = (
        r"^https?://[^/]+/(?P<slug>[^/]+/[^/]+?)(?:\.git)?/?$",
        r"^ssh://[^/]+/(?P<slug>[^/]+/[^/]+?)(?:\.git)?/?$",
        r"^[^@]+@[^:]+:(?P<slug>[^/]+/[^/]+?)(?:\.git)?/?$",
    )
    for pattern in patterns:
        match = re.match(pattern, remote.strip())
        if match:
            return validate_slug(match.group("slug"))
    raise ValueError(f"could not parse repository from origin URL: {remote}")


def repository_slug() -> str:
    env_repo = os.environ.get("GITHUB_REPOSITORY", "").strip()
    if env_repo:
        return validate_slug(env_repo)
    try:
        remote = run_git("remote", "get-url", "origin")
    except ValueError as error:
        raise ValueError(
            "could not find repository; pass --repo or set GITHUB_REPOSITORY"
        ) from error
    return slug_from_remote(remote)


def github_token() -> str:
    token = os.environ.get("GITHUB_TOKEN") or os.environ.get("GH_TOKEN")
    if not token:
        raise ValueError("GITHUB_TOKEN or GH_TOKEN is required")
    return token


def github_json(url: str, token: str, opener=urllib.request.urlopen) -> object:
    request = urllib.request.Request(
        url,
        headers={
            "Accept": "application/vnd.github+json",
            "Authorization": f"Bearer {token}",
            "User-Agent": "aethermail-main-ci-record",
            "X-GitHub-Api-Version": "2022-11-28",
        },
    )
    try:
        with opener(request, timeout=30) as response:
            return json.load(response)
    except urllib.error.HTTPError as error:
        raise ValueError(
            f"GitHub API request failed: HTTP {error.code} for {url}"
        ) from error
    except (urllib.error.URLError, OSError, json.JSONDecodeError) as error:
        raise ValueError(f"GitHub API request failed for {url}: {error}") from error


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


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description=(
            "Record or check the passing main CI run for a merge commit. "
            "The release readiness check reads the recorded file for the "
            "CI jobs. This check records no approval and creates no tag."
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
    args = parser.parse_args(argv)

    try:
        commit = run_git("rev-parse", "--verify", f"{args.commit}^{{commit}}")
        repo = validate_slug(args.repo) if args.repo else repository_slug()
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

        token = github_token()
        record = build_record(repo, commit, token, args.api_url)
        write_record(record, record_path)
    except (OSError, ValueError) as error:
        print(f"Main CI run check failed: {error}", file=sys.stderr)
        return 1

    print(
        f"Main CI run recorded for commit {commit}: run {record['run_id']} "
        f"({record['conclusion']}); {len(record['jobs'])} jobs passed; "
        f"record {record_check.display(record_path)}."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
