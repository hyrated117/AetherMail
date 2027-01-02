#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Check pre-tag release readiness without creating a tag or a release.

The check verifies that a release tag matches the app version and that the
recorded merge commit passed the required CI, licence and security checks.
It verifies the CodeQL check run against GitHub by commit and check name. The
main CI record file may be stored in a later commit. The tag must point to the
recorded merge commit, not to the record commit. The check only reads local
files, git data and GitHub Actions data. It never creates a tag, pushes, or
publishes a release.
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
import tomllib
import urllib.parse
import urllib.request
from dataclasses import dataclass
from pathlib import Path

sys.dont_write_bytecode = True

import main_ci_record as ci_record
from github_helpers import (
    github_json,
    github_token,
    repository_slug,
)

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_CI_RECORD = ci_record.DEFAULT_RECORD
VERSION_RE = re.compile(
    r"^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$"
)


@dataclass(frozen=True)
class RequiredCheckRun:
    name: str
    purpose: str


REQUIRED_CHECK_RUNS = (
    RequiredCheckRun("Analyze Rust", "CodeQL security analysis"),
)


def resolve_commit(ref: str, root: Path = ROOT) -> str:
    """Resolve a commit or ref in the repository at root."""
    try:
        result = subprocess.run(
            ["git", "rev-parse", "--verify", f"{ref}^{{commit}}"],
            cwd=root,
            text=True,
            capture_output=True,
        )
    except FileNotFoundError as error:
        raise ValueError("git is not installed") from error
    if result.returncode != 0:
        detail = (result.stderr or "").strip()
        message = f"could not resolve commit {ref!r}"
        if detail:
            message += f": {detail}"
        raise ValueError(message)
    return result.stdout.strip()


def find_tag_commit(tag: str, root: Path = ROOT) -> str | None:
    result = subprocess.run(
        ["git", "rev-parse", "--verify", "--quiet", f"refs/tags/{tag}^{{commit}}"],
        cwd=root,
        text=True,
        capture_output=True,
    )
    if result.returncode != 0:
        return None
    return result.stdout.strip()


def is_ancestor(ancestor: str, descendant: str, root: Path = ROOT) -> bool:
    """Return True when ancestor is an ancestor of descendant (or the same)."""
    result = subprocess.run(
        ["git", "merge-base", "--is-ancestor", ancestor, descendant],
        cwd=root,
        text=True,
        capture_output=True,
    )
    if result.returncode == 0:
        return True
    if result.returncode == 1:
        return False
    detail = (result.stderr or "").strip()
    message = f"git merge-base --is-ancestor {ancestor} {descendant} failed"
    if detail:
        message += f": {detail}"
    raise ValueError(message)


def recorded_commit_from_record(record_path: Path) -> str:
    """Return the merge commit that the main CI record describes."""
    record = ci_record.load_record(record_path)
    head_sha = record.get("head_sha")
    if (
        isinstance(head_sha, bool)
        or not isinstance(head_sha, str)
        or not head_sha.strip()
    ):
        raise ValueError("main CI record: head_sha must be a non-empty string")
    return head_sha.strip()


def resolve_tag_target(
    record_commit: str, commit_arg: str = "", root: Path = ROOT
) -> str:
    """Return the commit the release tag must point to.

    The tag targets the merge commit in the main CI record. The record file
    may be stored in a later commit, so the tag target is not HEAD. When
    --commit is given, it must name the recorded commit.
    """
    recorded = resolve_commit(record_commit, root)
    if not commit_arg.strip():
        return recorded
    commit = resolve_commit(commit_arg, root)
    if commit != recorded:
        raise ValueError(
            f"tag target commit {commit} is not the recorded commit {recorded}; "
            "the tag must point to the commit in the main CI record"
        )
    return commit


def check_tag_target(
    record_commit: str, commit_arg: str, tag: str, root: Path = ROOT
) -> str:
    """Return the tag target and check that an existing tag matches it."""
    target = resolve_tag_target(record_commit, commit_arg, root)
    tagged = find_tag_commit(tag, root)
    if tagged is not None and tagged != target:
        raise ValueError(
            f"tag {tag} points to {tagged}, not the recorded commit {target}"
        )
    return target


def check_record_in_later_commit(
    recorded: str, head: str, root: Path = ROOT
) -> None:
    """Check that the record commit is HEAD or an ancestor of HEAD."""
    if recorded == head:
        return
    if not is_ancestor(recorded, head, root):
        raise ValueError(
            f"recorded commit {recorded} is not an ancestor of HEAD {head}; "
            "store the record in the recorded commit or a later commit"
        )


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


def list_check_runs(
    repo: str,
    commit: str,
    check_name: str,
    token: str,
    api_url: str,
    opener=urllib.request.urlopen,
) -> list[dict]:
    url = (
        f"{api_url.rstrip('/')}/repos/{repo}/commits/"
        f"{urllib.parse.quote(commit)}/check-runs"
        f"?check_name={urllib.parse.quote_plus(check_name)}"
        "&filter=latest&per_page=100"
    )
    data = github_json(url, token, opener=opener)
    if not isinstance(data, dict) or not isinstance(data.get("check_runs"), list):
        raise ValueError(
            f"unexpected check-run response for {check_name!r} on {commit}"
        )
    return data["check_runs"]


def check_recorded_ci_run(
    record_path: Path,
    repo: str,
    commit: str,
    token: str,
    api_url: str,
    opener=urllib.request.urlopen,
) -> list[str]:
    return ci_record.verify_record_against_github(
        record_path, repo, commit, token, api_url, opener=opener
    )


def check_required_checks(
    repo: str,
    commit: str,
    token: str,
    api_url: str,
    ci_record_path: Path,
    opener=urllib.request.urlopen,
) -> list[str]:
    errors = check_recorded_ci_run(
        ci_record_path, repo, commit, token, api_url, opener=opener
    )
    for required in REQUIRED_CHECK_RUNS:
        prefix = f"check run {required.name!r} ({required.purpose}) for {commit}: "
        try:
            check_runs = list_check_runs(
                repo, commit, required.name, token, api_url, opener=opener
            )
        except ValueError as error:
            errors.append(f"{prefix}{error}")
            continue
        matching = [
            run
            for run in check_runs
            if isinstance(run, dict) and run.get("name") == required.name
        ]
        if not matching:
            errors.append(f"{prefix}no check run found")
            continue
        if len(matching) > 1:
            errors.append(
                f"{prefix}expected one check run, found {len(matching)}"
            )
            continue
        run = matching[0]
        if run.get("head_sha") != commit:
            errors.append(
                f"{prefix}commit is {run.get('head_sha')!r}, expected {commit!r}"
            )
        app = run.get("app")
        app_slug = app.get("slug") if isinstance(app, dict) else None
        if app_slug != "github-actions":
            errors.append(
                f"{prefix}app is {app_slug!r}, expected 'github-actions'"
            )
        if run.get("status") != "completed":
            errors.append(
                f"{prefix}not complete (status: {run.get('status')!r})"
            )
        elif run.get("conclusion") != "success":
            errors.append(
                f"{prefix}did not pass (conclusion: {run.get('conclusion')!r})"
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
        default="",
        help=(
            "tag target commit or ref (default: the commit recorded in the "
            "main CI record)"
        ),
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

        record_path = Path(args.ci_record)
        record_commit = recorded_commit_from_record(record_path)
        head = resolve_commit("HEAD")
        commit = check_tag_target(record_commit, args.commit, args.tag)
        check_record_in_later_commit(commit, head)
        tagged = find_tag_commit(args.tag)

        token = github_token()
        repo = repository_slug(args.repo)
        errors = check_required_checks(
            repo,
            commit,
            token,
            args.api_url,
            opener=opener,
            ci_record_path=record_path,
        )
    except ValueError as error:
        print(f"Release readiness check failed: {error}", file=sys.stderr)
        return 1

    if errors:
        for error in errors:
            print(f"error: {error}", file=sys.stderr)
        print("Release readiness check failed.", file=sys.stderr)
        return 1

    tag_state = (
        "tag points to the recorded commit" if tagged else "tag does not exist yet"
    )
    print(
        f"Release readiness passed for tag {args.tag} at recorded commit {commit}: "
        f"app version {app_version}; {tag_state}; required CI, licence and "
        "security checks passed."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
