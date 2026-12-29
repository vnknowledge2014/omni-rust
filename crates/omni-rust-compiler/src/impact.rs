//! Workspace blast-radius planner using `cargo metadata --no-deps --format-version 1`
//! and reverse-BFS over workspace crate dependencies.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};

use omni_rust_ports::{CommandSpec, OsProcessRunner, ProcessPort};
use omni_rust_up::resolver::resolve_for_workspace;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::CompilerError;

/// Reverse-dependency impact plan and targeted `cargo nextest` invocation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImpactPlanV1 {
    /// Changed file paths supplied by the caller.
    pub changed_files: Vec<String>,
    /// Directly modified and transitively impacted workspace crates.
    pub impacted_crates: Vec<String>,
    /// Exact targeted `cargo nextest run -p ...` command line.
    pub nextest_command: String,
    /// Human-readable summary of how the blast radius was computed.
    pub reason: String,
}

/// Maps `changed_files` to their owning workspace crates via `cargo metadata --no-deps --format-version 1`,
/// computes transitive reverse dependents via BFS, and emits an exact `cargo nextest run -p ...` command.
pub fn plan_impact(
    workspace_root: &Path,
    changed_files: &[String],
) -> Result<ImpactPlanV1, CompilerError> {
    let resolved = resolve_for_workspace(workspace_root, None)?;
    let mut spec = CommandSpec::new(
        resolved.cargo_path.to_string_lossy().into_owned(),
        ["metadata", "--no-deps", "--format-version", "1"],
    );
    spec.cwd = Some(workspace_root.to_path_buf());
    spec.env_set = resolved
        .env_overrides
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    spec.timeout_ms = 30_000;
    spec.max_output_bytes = 8 * 1024 * 1024;

    let runner = OsProcessRunner::new();
    let out = runner.run(&spec)?;
    if out.timed_out || !out.success() {
        return Err(CompilerError::CommandFailed {
            program: resolved.cargo_path.display().to_string(),
            status: out.exit_code,
            stderr: out.stderr_lossy(),
        });
    }

    let meta: Value = serde_json::from_str(&out.stdout_lossy())?;
    plan_impact_from_metadata(workspace_root, &meta, changed_files)
}

fn plan_impact_from_metadata(
    workspace_root: &Path,
    meta: &Value,
    changed_files: &[String],
) -> Result<ImpactPlanV1, CompilerError> {
    let packages = meta
        .get("packages")
        .and_then(Value::as_array)
        .ok_or_else(|| CompilerError::Json {
            message: "cargo metadata missing 'packages' array".to_owned(),
        })?;

    let canonical_ws =
        fs::canonicalize(workspace_root).unwrap_or_else(|_| workspace_root.to_path_buf());

    let mut ws_names = BTreeSet::new();
    let mut crate_roots: Vec<(PathBuf, String)> = Vec::new();
    let mut raw_deps: Vec<(String, String)> = Vec::new();

    for pkg in packages {
        let Some(name) = pkg.get("name").and_then(Value::as_str) else {
            continue;
        };
        let Some(manifest_str) = pkg.get("manifest_path").and_then(Value::as_str) else {
            continue;
        };
        let manifest_path = Path::new(manifest_str);
        let crate_dir = manifest_path.parent().unwrap_or(manifest_path);
        let canonical_dir = fs::canonicalize(crate_dir).unwrap_or_else(|_| crate_dir.to_path_buf());

        ws_names.insert(name.to_owned());
        crate_roots.push((canonical_dir, name.to_owned()));

        if let Some(deps) = pkg.get("dependencies").and_then(Value::as_array) {
            for dep in deps {
                if let Some(dep_name) = dep.get("name").and_then(Value::as_str) {
                    raw_deps.push((name.to_owned(), dep_name.to_owned()));
                }
            }
        }
    }

    // Build reverse dependency graph: dep -> { dependents in workspace }.
    let mut rev_deps: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (pkg_name, dep_name) in raw_deps {
        if ws_names.contains(&dep_name) {
            rev_deps.entry(dep_name).or_default().insert(pkg_name);
        }
    }

    // Longest-path-first matching handles nested crates cleanly.
    crate_roots.sort_by_key(|(path, _)| std::cmp::Reverse(path.components().count()));

    let mut direct_crates = BTreeSet::new();
    let mut root_manifest_changed = false;

    for raw_file in changed_files {
        let normalized = normalize_changed_path(&canonical_ws, raw_file);
        if let Ok(rel) = normalized.strip_prefix(&canonical_ws)
            && matches!(
                rel.to_str(),
                Some("Cargo.toml" | "Cargo.lock" | "rust-toolchain.toml" | "rust-toolchain")
            )
        {
            root_manifest_changed = true;
            continue;
        }
        if let Some((_, crate_name)) = crate_roots
            .iter()
            .find(|(root, _)| normalized.starts_with(root))
        {
            direct_crates.insert(crate_name.clone());
        }
    }

    if root_manifest_changed {
        direct_crates.extend(ws_names.iter().cloned());
    }

    // Reverse-BFS from directly changed crates.
    let mut impacted: Vec<String> = Vec::new();
    let mut visited = BTreeSet::new();
    let mut queue = VecDeque::new();

    for name in &direct_crates {
        if visited.insert(name.clone()) {
            impacted.push(name.clone());
            queue.push_back(name.clone());
        }
    }

    let mut transitive_added = 0usize;
    while let Some(current) = queue.pop_front() {
        if let Some(dependents) = rev_deps.get(&current) {
            for dep in dependents {
                if visited.insert(dep.clone()) {
                    impacted.push(dep.clone());
                    queue.push_back(dep.clone());
                    transitive_added = transitive_added.saturating_add(1);
                }
            }
        }
    }

    let nextest_command = if impacted.is_empty() {
        String::new()
    } else {
        let filters: Vec<String> = impacted.iter().map(|c| format!("-p {c}")).collect();
        format!("cargo nextest run {}", filters.join(" "))
    };

    let reason = if root_manifest_changed {
        format!(
            "root workspace manifest changed; all {} workspace crate(s) impacted",
            impacted.len()
        )
    } else if impacted.is_empty() {
        "no changed files mapped to workspace crates".to_owned()
    } else {
        format!(
            "{} directly changed crate(s) and {} transitive reverse-dependent crate(s) impacted",
            direct_crates.len(),
            transitive_added
        )
    };

    Ok(ImpactPlanV1 {
        changed_files: changed_files.to_vec(),
        impacted_crates: impacted,
        nextest_command,
        reason,
    })
}

fn normalize_changed_path(canonical_ws: &Path, raw: &str) -> PathBuf {
    let p = Path::new(raw);
    let candidate = if p.is_absolute() {
        p.to_path_buf()
    } else {
        canonical_ws.join(p)
    };
    fs::canonicalize(&candidate).unwrap_or(candidate)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reverse_bfs_selects_only_downstream_dependents() {
        let ws = tempfile::tempdir().unwrap();
        let ws_canon = fs::canonicalize(ws.path()).unwrap();
        let meta = json!({
            "packages": [
                {
                    "name": "a",
                    "manifest_path": ws_canon.join("crates/a/Cargo.toml").display().to_string(),
                    "dependencies": []
                },
                {
                    "name": "b",
                    "manifest_path": ws_canon.join("crates/b/Cargo.toml").display().to_string(),
                    "dependencies": [{ "name": "a" }]
                },
                {
                    "name": "c",
                    "manifest_path": ws_canon.join("crates/c/Cargo.toml").display().to_string(),
                    "dependencies": [{ "name": "b" }]
                },
                {
                    "name": "unrelated",
                    "manifest_path": ws_canon.join("crates/unrelated/Cargo.toml").display().to_string(),
                    "dependencies": []
                }
            ]
        });

        let plan = plan_impact_from_metadata(ws.path(), &meta, &["crates/b/src/lib.rs".to_owned()])
            .unwrap();
        assert_eq!(plan.impacted_crates, vec!["b", "c"]);
        assert_eq!(plan.nextest_command, "cargo nextest run -p b -p c");
    }
}
