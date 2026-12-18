// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Workspace dependency boundary for the core storage guard.

use std::path::Path;
use std::process::Command;

use serde_json::Value;

#[test]
fn only_core_depends_on_storage() {
    let violations = storage_dependency_violations(&workspace_metadata());

    assert!(
        violations.is_empty(),
        "only aethermail-core may depend on aethermail-storage; remove the direct dependency from: {}",
        violations.join(", ")
    );
}

#[test]
fn reports_storage_dependencies_outside_core() {
    let metadata = serde_json::json!({
        "packages": [
            {
                "name": "aethermail-core",
                "dependencies": [{ "name": "aethermail-storage" }]
            },
            {
                "name": "aethermail-cli",
                "dependencies": [{ "name": "aethermail-storage", "kind": "dev" }]
            },
            {
                "name": "aethermail-security",
                "dependencies": [{ "name": "aethermail-core" }]
            }
        ]
    });

    assert_eq!(
        storage_dependency_violations(&metadata),
        vec!["aethermail-cli".to_owned()]
    );
}

fn storage_dependency_violations(metadata: &Value) -> Vec<String> {
    let packages = metadata["packages"]
        .as_array()
        .expect("cargo metadata includes packages");
    let mut violations = Vec::new();

    for package in packages {
        let name = package["name"]
            .as_str()
            .expect("workspace package has a name");
        if name == "aethermail-core" {
            continue;
        }
        let dependencies = package["dependencies"]
            .as_array()
            .expect("workspace package has dependencies");
        if dependencies
            .iter()
            .any(|dependency| dependency["name"].as_str() == Some("aethermail-storage"))
        {
            violations.push(name.to_owned());
        }
    }

    violations
}

fn workspace_metadata() -> Value {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workspace = manifest_dir
        .ancestors()
        .find(|directory| {
            directory.join("Cargo.toml").is_file() && directory.join("crates").is_dir()
        })
        .expect("core manifest directory has a workspace root");
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .args([
            "metadata",
            "--no-deps",
            "--format-version",
            "1",
            "--locked",
            "--manifest-path",
        ])
        .arg(workspace.join("Cargo.toml"))
        .output()
        .expect("run cargo metadata");

    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("cargo metadata output is valid JSON")
}
