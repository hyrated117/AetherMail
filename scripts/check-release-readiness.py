#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Check pre-tag release readiness without creating a tag or a release.

The check verifies that a release tag matches the app version and that the
candidate commit passed the required CI, licence and security checks. It only
reads local files, git data and GitHub Actions data. It never creates a tag,
pushes, or publishes a release.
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
from dataclasses import dataclass
from pathlib import Path

sys.dont_write_bytecode = True

import main_ci_record as ci_record

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_CI_RECORD = ci_record.DEFAULT_RECORD
VERSION_RE = re.compile(
    r"^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$"
)
SLUG_RE = re.compile(r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$")


@dataclass(frozen=True)
class RequiredJob:
    workflow: str
    name: str
    purpose: str


REQUIRED_JOBS = (
    RequiredJob("codeql.yml", "Analyze Rust", "CodeQL security analysis"),
)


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


def find_tag_commit(tag: str) -> str | None:
    result = subprocess.run(
        ["git", "rev-parse", "--verify", "--quiet", f"refs/tags/{tag}^{{commit}}"],
        cwd=ROOT,
        text=True,
        capture_output=True,
    )
    if result.returncode != 0:
        return None
    return result.stdout.strip()


def tag_version(tag: str) -> str:
    if not tag.startswith("v"):
        raise ValueError(f"tag {tag!r} must start with 'v'")
    version = tag[1:]
    if not VERSION_RE.fullmatch(version):
        raise ValueError(f"tag {tag!r} is not in the form vMAJOR.MINOR.PATCH")
    return version


def load_app_version(root: Path = ROOT) -> str:
    try:
        with (root / "Cargo.toml").open("rb") as handle:
            workspace = tomllib.load(handle)
        with (root / "crates" / "app" / "Cargo.toml").open("rb") as handle:
            app = tomllib.load(handle)
    except (OSError, tomllib.TOMLDecodeError) as error:
        raise ValueError(f"could not read Cargo manifest: {error}") from error

    workspace_package = workspace.get("workspace", {}).get("package", {})
    workspace_version = workspace_package.get("version")
    if not isinstance(workspace_version, str) or not workspace_version:
        raise ValueError("Cargo.toml has no workspace.package.version")

    package = app.get("package")
    if not isinstance(package, dict) or package.get("name") != "aethermail-app":
        raise ValueError(
            "crates/app/Cargo.toml must define the aethermail-app package"
        )

    version = package.get("version")
    if isinstance(version, dict) and version.get("workspace") is True:
        return workspace_version
    if isinstance(version, str) and version:
        return version
    raise ValueError("crates/app/Cargo.toml has no package version")


def check_lockfile_version(version: str, root: Path = ROOT) -> None:
    try:
        with (root / "Cargo.lock").open("rb") as handle:
            lock = tomllib.load(handle)
    except (OSError, tomllib.TOMLDecodeError) as error:
        raise ValueError(f"could not read Cargo.lock: {error}") from error

    packages = lock.get("package")
    if not isinstance(packages, list):
        raise ValueError("Cargo.lock has no package list")
    matches = [
        package
        for package in packages
        if isinstance(package, dict) and package.get("name") == "aethermail-app"
    ]
    if len(matches) != 1:
        raise ValueError("Cargo.lock must contain exactly one aethermail-app entry")
    if matches[0].get("version") != version:
        raise ValueError(
            "Cargo.lock has aethermail-app version "
            f"{matches[0].get('version')}, not {version}"
        )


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


def github_json(
    url: str, token: str, opener=urllib.request.urlopen
) -> object:
    request = urllib.request.Request(
        url,
        headers={
            "Accept": "application/vnd.github+json",
            "Authorization": f"Bearer {token}",
            "User-Agent": "aethermail-release-readiness",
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


def list_workflow_runs(
    repo: str,
    workflow: str,
    commit: str,
    token: str,
    api_url: str,
    opener=urllib.request.urlopen,
) -> list[dict]:
    url = (
        f"{api_url.rstrip('/')}/repos/{repo}/actions/workflows/"
        f"{urllib.parse.quote(workflow)}/runs"
        f"?head_sha={urllib.parse.quote(commit)}&per_page=100"
    )
    data = github_json(url, token, opener=opener)
    if not isinstance(data, dict) or not isinstance(data.get("workflow_runs"), list):
        raise ValueError(f"unexpected response for workflow {workflow}")
    return data["workflow_runs"]


def get_workflow_run(
    repo: str,
    run_id: int,
    token: str,
    api_url: str,
    opener=urllib.request.urlopen,
) -> dict:
    url = f"{api_url.rstrip('/')}/repos/{repo}/actions/runs/{run_id}"
    data = github_json(url, token, opener=opener)
    if not isinstance(data, dict):
        raise ValueError(f"unexpected run response for run {run_id}")
    return data


def list_run_jobs(
    repo: str,
    run_id: int,
    token: str,
    api_url: str,
    opener=urllib.request.urlopen,
) -> list[dict]:
    url = (
        f"{api_url.rstrip('/')}/repos/{repo}/actions/runs/{run_id}"
        "/jobs?per_page=100"
    )
    data = github_json(url, token, opener=opener)
    if not isinstance(data, dict) or not isinstance(data.get("jobs"), list):
        raise ValueError(f"unexpected job response for run {run_id}")
    return data["jobs"]


def check_recorded_ci_run(
    record_path: Path,
    repo: str,
    commit: str,
    token: str,
    api_url: str,
    opener=urllib.request.urlopen,
) -> list[str]:
    errors, record = ci_record.load_and_check(record_path, commit, repo)
    if errors or record is None:
        return errors
    run_id = record["run_id"]
    prefix = f"main CI run {run_id} on GitHub: "
    try:
        run = get_workflow_run(repo, run_id, token, api_url, opener=opener)
        jobs = list_run_jobs(repo, run_id, token, api_url, opener=opener)
    except ValueError as error:
        return [f"{prefix}{error}"]

    if run.get("head_sha") != commit:
        errors.append(
            f"{prefix}commit is {run.get('head_sha')!r}, expected {commit!r}"
        )
    if run.get("name") != ci_record.WORKFLOW_NAME:
        errors.append(
            f"{prefix}workflow name is {run.get('name')!r}, "
            f"expected {ci_record.WORKFLOW_NAME!r}"
        )
    if run.get("event") != "push" or run.get("head_branch") != "main":
        errors.append(
            f"{prefix}run is event {run.get('event')!r} on branch "
            f"{run.get('head_branch')!r}, expected push on main"
        )
    if run.get("status") != "completed":
        errors.append(
            f"{prefix}run is not complete (status: {run.get('status')!r})"
        )
    if run.get("conclusion") != "success":
        errors.append(
            f"{prefix}run did not pass (conclusion: {run.get('conclusion')!r})"
        )

    github_jobs: dict[str, tuple[object, object]] = {}
    for index, job in enumerate(jobs):
        if not isinstance(job, dict):
            errors.append(f"{prefix}job {index} is not an object")
            continue
        name = job.get("name")
        if not isinstance(name, str) or not name.strip():
            errors.append(f"{prefix}job {index} has no name")
            continue
        name = name.strip()
        if name in github_jobs:
            errors.append(f"{prefix}job {name!r} appears more than once")
            continue
        status = job.get("status")
        conclusion = job.get("conclusion")
        github_jobs[name] = (status, conclusion)
        if status != "completed":
            errors.append(
                f"{prefix}job {name!r} is not complete (status: {status!r})"
            )
        elif conclusion != "success":
            errors.append(
                f"{prefix}job {name!r} did not pass (conclusion: {conclusion!r})"
            )
    for name in ci_record.REQUIRED_CI_JOB_NAMES:
        if name not in github_jobs:
            errors.append(f"{prefix}required job {name!r} is missing")

    recorded_jobs = {
        job["name"]: (job.get("status"), job.get("conclusion"))
        for job in record["jobs"]
    }
    if github_jobs != recorded_jobs:
        errors.append(f"{prefix}jobs do not match the recorded job list")
    return errors


def check_required_jobs(
    repo: str,
    commit: str,
    branch: str,
    token: str,
    api_url: str,
    ci_record_path: Path,
    opener=urllib.request.urlopen,
) -> list[str]:
    errors = check_recorded_ci_run(
        ci_record_path, repo, commit, token, api_url, opener=opener
    )
    workflows = sorted({job.workflow for job in REQUIRED_JOBS})
    for workflow in workflows:
        runs = list_workflow_runs(
            repo, workflow, commit, token, api_url, opener=opener
        )
        matching = [
            run
            for run in runs
            if isinstance(run, dict)
            and run.get("head_sha") == commit
            and run.get("event") == "push"
            and run.get("head_branch") == branch
        ]
        if not matching:
            errors.append(
                f"no push run of {workflow} on {branch} for commit {commit}"
            )
            continue
        matching.sort(
            key=lambda run: (str(run.get("created_at", "")), run.get("id", 0) or 0),
            reverse=True,
        )
        run = matching[0]
        if run.get("status") != "completed":
            errors.append(
                f"{workflow} run for {commit} is not complete "
                f"(status: {run.get('status')})"
            )
            continue
        if run.get("conclusion") != "success":
            errors.append(
                f"{workflow} run for {commit} did not pass "
                f"(conclusion: {run.get('conclusion')})"
            )
            continue
        run_id = run.get("id")
        if not isinstance(run_id, int):
            errors.append(f"{workflow} run for {commit} has no numeric id")
            continue
        jobs = list_run_jobs(repo, run_id, token, api_url, opener=opener)
        jobs_by_name = {
            job.get("name"): job for job in jobs if isinstance(job, dict)
        }
        for required in REQUIRED_JOBS:
            if required.workflow != workflow:
                continue
            job = jobs_by_name.get(required.name)
            if job is None:
                errors.append(
                    f"{workflow}: required job {required.name!r} "
                    f"({required.purpose}) not found for {commit}"
                )
            elif job.get("status") != "completed":
                errors.append(
                    f"{workflow}: job {required.name!r} is not complete "
                    f"(status: {job.get('status')})"
                )
            elif job.get("conclusion") != "success":
                errors.append(
                    f"{workflow}: job {required.name!r} did not pass "
                    f"(conclusion: {job.get('conclusion')})"
                )
    return errors


def main(
    argv: list[str] | None = None,
    opener=urllib.request.urlopen,
) -> int:
    parser = argparse.ArgumentParser(
        description=(
            "Check that a release tag matches the app version and that the "
            "candidate commit passed the required CI, licence and security "
            "checks. This check never creates a tag or a release."
        )
    )
    parser.add_argument(
        "--tag",
        required=True,
        help="release tag to check, for example v0.1.0",
    )
    parser.add_argument(
        "--commit",
        default="HEAD",
        help="candidate commit or ref to check (default: HEAD)",
    )
    parser.add_argument(
        "--branch",
        default="main",
        help="branch for the remaining push run checks (default: main)",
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
        "--ci-record",
        default=str(DEFAULT_CI_RECORD),
        help=(
            "path to the recorded passing main CI run for the CI jobs "
            "(default: docs/release-evidence/main-ci-run.json)"
        ),
    )
    args = parser.parse_args(argv)

    try:
        version = tag_version(args.tag)
        app_version = load_app_version()
        check_lockfile_version(app_version)
        if version != app_version:
            raise ValueError(
                f"tag {args.tag} does not match app version {app_version}"
            )

        commit = run_git("rev-parse", "--verify", f"{args.commit}^{{commit}}")
        tagged = find_tag_commit(args.tag)
        if tagged is not None and tagged != commit:
            raise ValueError(
                f"tag {args.tag} points to {tagged}, not {commit}"
            )

        token = github_token()
        repo = validate_slug(args.repo) if args.repo else repository_slug()
        errors = check_required_jobs(
            repo,
            commit,
            args.branch,
            token,
            args.api_url,
            opener=opener,
            ci_record_path=Path(args.ci_record),
        )
    except ValueError as error:
        print(f"Release readiness check failed: {error}", file=sys.stderr)
        return 1

    if errors:
        for error in errors:
            print(f"error: {error}", file=sys.stderr)
        print("Release readiness check failed.", file=sys.stderr)
        return 1

    tag_state = "tag points to the commit" if tagged else "tag does not exist yet"
    print(
        f"Release readiness passed for tag {args.tag} at commit {commit}: "
        f"app version {app_version}; {tag_state}; required CI, licence and "
        "security checks passed."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
