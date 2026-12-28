#!/usr/bin/env python3
# Copyright © 2026 AetherMail Contributors
# SPDX-License-Identifier: Apache-2.0
"""Shared SPDX SBOM metadata validation.

This module holds the pinned Syft version and release commit rules used by
scripts/check-spdx-sbom.py and scripts/verify-release.py. It records no
decision and approves nothing.
"""

from __future__ import annotations

import re

PINNED_SYFT_VERSION = "1.57.2"
PINNED_SYFT_TOOL = f"Tool: syft-{PINNED_SYFT_VERSION}"
SOURCE_NAME_PREFIX = "aethermail@"
COMMIT_RE = re.compile(r"[0-9a-f]{40}")


class SpdxMetadataError(ValueError):
    """Raised when SPDX SBOM metadata fails a required check."""


def normalize_commit(value: str) -> str:
    commit = value.strip().lower()
    if COMMIT_RE.fullmatch(commit) is None:
        raise ValueError(f"commit must be a full 40-character SHA: {value!r}")
    return commit


def check_spdx_metadata(document: object, commit: str) -> None:
    if not isinstance(document, dict):
        raise SpdxMetadataError("SPDX document is not a JSON object")
    creation = document.get("creationInfo")
    if not isinstance(creation, dict):
        raise SpdxMetadataError("SPDX document has no creationInfo object")
    creators = creation.get("creators")
    if (
        not isinstance(creators, list)
        or not creators
        or not all(isinstance(creator, str) and creator for creator in creators)
    ):
        raise SpdxMetadataError("SPDX creationInfo has no valid creators list")
    tools = [creator for creator in creators if creator.startswith("Tool: ")]
    if tools != [PINNED_SYFT_TOOL]:
        found = ", ".join(repr(tool) for tool in tools) if tools else "none"
        raise SpdxMetadataError(
            f"SPDX SBOM must be made with pinned Syft v{PINNED_SYFT_VERSION}; "
            f"found tool creators: {found}"
        )
    name = document.get("name")
    expected = f"{SOURCE_NAME_PREFIX}{commit}"
    if name != expected:
        raise SpdxMetadataError(
            f"SPDX SBOM source name is {name!r}; expected {expected!r} "
            f"for release commit {commit}"
        )
