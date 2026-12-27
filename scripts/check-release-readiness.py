#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Check pre-tag release readiness without creating a tag or release.

The check reads the aethermail-app version from Cargo.toml and checks that the
proposed tag is v<version>. It then reads GitHub Actions runs for the commit
and requires the latest CI and CodeQL runs to be complete and successful, with
every required job successful. Set GITHUB_TOKEN first. This script only reads
data.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import tomllib
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_REPO = "hyrated117/AetherMail"
API_ROOT = "https://api.github.com"
USER_AGENT = "aethermail-release-readiness"
COMMIT_RE = re.compile(r"^[0-9a-fA-F]{40}$")
REPO_RE = re.compile(r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$")

REQUIRED_WORKFLOWS = {
    ".github/workflows/ci.yml": (
        "Format, lint and test",
        "Rust 1.94.0 minimum version",
        "Generate and validate SPDX SBOM",
        "Check x86_64-apple-darwin security crate",
        "Check x86_64-pc-windows-msvc security crate",
        "Dependency policy",
        "Security audit",
        "Workflow lint and policy",
        "Documentation links",
    ),
    ".github/workflows/codeql.yml": ("Analyze Rust",),
}


def load_toml(path: Path) -> dict[str, object]:
    try:
        with path.open("rb") as handle:
            data = tomllib.load(handle)
    except (OSError, tomllib.TOMLDecodeError) as error:
        raise ValueError(f"could not read {path}: {error}") from error
    if not isinstance(data, dict):
        raise ValueError(f"{path} is not a TOML table")
    return data


def resolve_app_version(root: Path = ROOT) -> str:
    app_path = root / "crates" / "app" / "Cargo.toml"
    package = load_toml(app_path).get("package")
    if not isinstance(package, dict):
        raise ValueError(f"{app_path} has no package table")
    version = package.get("version")
    if isinstance(version, dict):
        if version.get("workspace") is not True:
            raise ValueError(f"{app_path} has an unsupported package.version value")
        workspace_table = load_toml(root / "Cargo.toml").get("workspace")
        workspace_package = (
            workspace_table.get("package")
            if isinstance(workspace_table, dict)
            else None
        )
        version = (
            workspace_package.get("version")
            if isinstance(workspace_package, dict)
            else None
        )
    if not isinstance(version, str) or not version:
        raise ValueError(f"{app_path} has no string package.version")
    return version


def normalize_commit(value: str) -> str:
    commit = value.strip().lower()
    if COMMIT_RE.fullmatch(commit) is None:
        raise ValueError(f"commit must be a full 40-character SHA: {value!r}")
    return commit


def current_head(root: Path = ROOT) -> str:
    try:
        result = subprocess.run(
            ["git", "rev-parse", "--verify", "HEAD"],
            cwd=root,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            check=False,
        )
    except OSError as error:
        raise ValueError(f"could not run git: {error}") from error
    if result.returncode != 0:
        raise ValueError("could not read the current HEAD commit")
    return normalize_commit(result.stdout)


def read_json(path: str, token: str) -> object:
    request = urllib.request.Request(
        f"{API_ROOT}{path}",
        headers={
            "Authorization": f"Bearer {token}",
            "Accept": "application/vnd.github+json",
            "X-GitHub-Api-Version": "2022-11-28",
            "User-Agent": USER_AGENT,
        },
    )
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return json.load(response)
    except urllib.error.HTTPError as error:
        raise ValueError(
            f"GitHub API request failed: HTTP {error.code}: {error.reason}"
        ) from error
    except urllib.error.URLError as error:
        raise ValueError(f"GitHub API request failed: {error.reason}") from error
    except (OSError, json.JSONDecodeError) as error:
        raise ValueError(f"GitHub API request failed: {error}") from error


def fetch_runs(repo: str, commit: str, token: str) -> list[dict[str, object]]:
    runs: list[dict[str, object]] = []
    page = 1
    while True:
        query = urllib.parse.urlencode(
            {"head_sha": commit, "per_page": 100, "page": page}
        )
        data = read_json(f"/repos/{repo}/actions/runs?{query}", token)
        if not isinstance(data, dict):
            raise ValueError("GitHub API run response is not an object")
        batch = data.get("workflow_runs")
        if not isinstance(batch, list) or not all(
            isinstance(item, dict) for item in batch
        ):
            raise ValueError("GitHub API run response has no valid workflow_runs list")
        runs.extend(batch)
        total = data.get("total_count")
        if len(batch) < 100 or (isinstance(total, int) and len(runs) >= total):
            return runs
        page += 1


def fetch_jobs(
    repo: str, run_id: int, token: str
) -> list[dict[str, object]]:
    jobs: list[dict[str, object]] = []
    page = 1
    while True:
        query = urllib.parse.urlencode({"per_page": 100, "page": page})
        data = read_json(
            f"/repos/{repo}/actions/runs/{run_id}/jobs?{query}", token
        )
        if not isinstance(data, dict):
            raise ValueError("GitHub API job response is not an object")
        batch = data.get("jobs")
        if not isinstance(batch, list) or not all(
            isinstance(item, dict) for item in batch
        ):
            raise ValueError("GitHub API job response has no valid jobs list")
        jobs.extend(batch)
        total = data.get("total_count")
        if len(batch) < 100 or (isinstance(total, int) and len(jobs) >= total):
            return jobs
        page += 1


def latest_workflow_run(
    runs: list[dict[str, object]], workflow_path: str, commit: str
) -> dict[str, object]:
    matches: list[tuple[int, dict[str, object]]] = []
    for run in runs:
        path = str(run.get("path", "")).lstrip("/")
        head = run.get("head_sha")
        if path != workflow_path or not isinstance(head, str) or head.lower() != commit:
            continue
        run_id = run.get("id")
        if not isinstance(run_id, int):
            raise ValueError(f"{workflow_path} run has no integer id")
        matches.append((run_id, run))
    if not matches:
        raise ValueError(f"No {workflow_path} run found for commit {commit}")
    return max(matches, key=lambda item: item[0])[1]


def check_required_jobs(
    workflow_path: str,
    run_id: int,
    jobs: list[dict[str, object]],
    required_jobs: tuple[str, ...],
) -> None:
    seen: dict[str, list[object]] = {}
    for job in jobs:
        name = job.get("name")
        if not isinstance(name, str):
            raise ValueError(f"{workflow_path} run {run_id} has a job with no name")
        seen.setdefault(name, []).append(job.get("conclusion"))
    for required in required_jobs:
        conclusions = seen.get(required)
        if not conclusions:
            raise ValueError(
                f"{workflow_path} run {run_id} is missing required job {required!r}"
            )
        if any(conclusion != "success" for conclusion in conclusions):
            values = ", ".join(
                conclusion if isinstance(conclusion, str) else "unknown"
                for conclusion in conclusions
            )
            raise ValueError(
                f"{workflow_path} run {run_id} job {required!r} "
                f"did not pass (conclusion: {values})"
            )


def check_workflow_run(
    repo: str,
    commit: str,
    token: str,
    workflow_path: str,
    required_jobs: tuple[str, ...],
    runs: list[dict[str, object]],
) -> int:
    run = latest_workflow_run(runs, workflow_path, commit)
    run_id = run.get("id")
    if not isinstance(run_id, int):
        raise ValueError(f"{workflow_path} run has no integer id")
    status = run.get("status")
    if status != "completed":
        raise ValueError(
            f"Latest {workflow_path} run {run_id} for commit {commit} "
            f"is not complete (status: {status or 'unknown'})"
        )
    conclusion = run.get("conclusion")
    if conclusion != "success":
        raise ValueError(
            f"Latest {workflow_path} run {run_id} for commit {commit} "
            f"did not pass (conclusion: {conclusion or 'unknown'})"
        )
    jobs = fetch_jobs(repo, run_id, token)
    check_required_jobs(workflow_path, run_id, jobs, required_jobs)
    return run_id


def main() -> int:
    parser = argparse.ArgumentParser(
        description=(
            "Check that a proposed release tag matches the app version and "
            "that the commit passed the required CI and CodeQL jobs. This "
            "script does not create a tag or publish a release."
        )
    )
    parser.add_argument(
        "--tag",
        required=True,
        help="proposed release tag, for example v0.1.0",
    )
    parser.add_argument(
        "--commit",
        help="full 40-character commit SHA to check (default: current HEAD)",
    )
    parser.add_argument(
        "--repo",
        default=os.environ.get("GITHUB_REPOSITORY", DEFAULT_REPO),
        help=f"GitHub repository in owner/name form (default: {DEFAULT_REPO})",
    )
    args = parser.parse_args()

    try:
        version = resolve_app_version(ROOT)
        expected_tag = f"v{version}"
        if args.tag != expected_tag:
            raise ValueError(
                f"Tag {args.tag!r} does not match aethermail-app version "
                f"{version}; expected {expected_tag!r}"
            )
        commit = (
            normalize_commit(args.commit) if args.commit else current_head(ROOT)
        )
        if REPO_RE.fullmatch(args.repo) is None:
            raise ValueError("--repo must use the owner/name form")
        token = os.environ.get("GITHUB_TOKEN")
        if not token:
            raise ValueError(
                "Set GITHUB_TOKEN to read GitHub Actions results"
            )
        runs = fetch_runs(args.repo, commit, token)
        checked: list[tuple[str, int, int]] = []
        for path, jobs in REQUIRED_WORKFLOWS.items():
            run_id = check_workflow_run(
                args.repo, commit, token, path, jobs, runs
            )
            checked.append((path, run_id, len(jobs)))
    except (OSError, ValueError) as error:
        print(f"Release readiness check failed: {error}", file=sys.stderr)
        return 1

    print(f"Tag {args.tag} matches aethermail-app version {version}.")
    print(f"Commit {commit} passed required CI, licence and security checks:")
    for path, run_id, count in checked:
        print(f"- {path}: run {run_id}, {count} required jobs passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
