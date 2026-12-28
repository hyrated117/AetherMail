# SPDX SBOM fixtures

`syft-1.58.0-trimmed.spdx.json` is a trimmed copy of real output from Syft
1.58.0. It was made with:

```sh
syft dir:. -o spdx-json=aethermail-linux-x86_64.spdx.json
```

The document keeps the real Syft format and fields. It keeps five packages:
the document root (`.`), `serde 1.0.230`, `autocfg 1.5.2`,
`aethermail-cli 0.1.0` and one GitHub Actions entry.

## Declared licence field

Syft 1.58.0 sets `licenseDeclared` to `NOASSERTION` for every package in a
repository scan, including every Cargo crate. It reads `Cargo.lock`, which has
no licence expression. `scripts/enrich-spdx-licences.py` fills the field from
`release-crates.csv` before the coverage check runs.

Syft also writes these real details:

- a document root package named `.` with no `versionInfo`;
- sourced Cargo crates with a `pkg:cargo/<name>@<version>` purl;
- workspace crates with CPE references and no Cargo purl;
- non-Cargo packages, for example GitHub Actions entries with
  `pkg:github/...` purls.

The tests use this fixture to confirm that the check ignores document root and
non-Cargo packages, and fails closed on missing or wrong declared licences
until the licence update step fills them. This fixture records no approval and
changes no gate decision.
