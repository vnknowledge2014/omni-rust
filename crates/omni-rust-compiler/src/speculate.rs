//! Speculative multi-candidate patch evaluation inside isolated temporary overlays
//! that never mutate the source workspace.

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::Instant;

use omni_rust_borrow::parse_rustc_json_diagnostics;
use omni_rust_core::schema::{RustVersion, SpeculativeCandidateV1, SpeculativePatchReportV1};
use omni_rust_ports::{CommandSpec, OsProcessRunner, ProcessPort};
use omni_rust_up::resolver::resolve_for_workspace;
use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::CompilerError;

/// Candidate file patch evaluated speculatively in an isolated overlay copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatchProposal {
    /// Unique identifier for this candidate patch.
    pub id: String,
    /// Human-readable description of the proposed change.
    pub description: String,
    /// Workspace-relative target file path (must not contain `..` or be absolute).
    pub rel_path: String,
    /// Full replacement file contents to test.
    pub new_content: String,
}

/// Evaluates all `proposals` against isolated temporary overlays of `workspace_root`
/// without ever modifying `workspace_root`.
///
/// Passing candidates are ranked by `(error_count, warning_count, added_clone_count, compile_ms)`
/// so clean structural repairs strictly beat `.clone()` workarounds.
pub fn speculate_patches(
    workspace_root: &Path,
    proposals: &[PatchProposal],
    requested_msrv: Option<RustVersion>,
) -> Result<SpeculativePatchReportV1, CompilerError> {
    if proposals.is_empty() {
        return Ok(SpeculativePatchReportV1 {
            winner_id: None,
            candidates: Vec::new(),
        });
    }

    for proposal in proposals {
        validate_rel_path(&proposal.rel_path)?;
    }

    let resolved = resolve_for_workspace(workspace_root, requested_msrv)?;
    let base_tmp = tempfile::tempdir().map_err(|err| CompilerError::Io {
        path: "tempdir".to_owned(),
        message: err.to_string(),
    })?;
    let shared_target_dir = base_tmp.path().join("shared-target");
    fs::create_dir_all(&shared_target_dir).map_err(|err| CompilerError::Io {
        path: shared_target_dir.display().to_string(),
        message: err.to_string(),
    })?;

    let runner = OsProcessRunner::new();
    let is_cargo_workspace = workspace_root.join("Cargo.toml").is_file();
    let mut candidates = Vec::with_capacity(proposals.len());
    let mut clone_deltas: Vec<usize> = Vec::with_capacity(proposals.len());

    for (idx, proposal) in proposals.iter().enumerate() {
        let overlay_dir = base_tmp.path().join(format!("overlay-{idx}"));
        copy_minimal_workspace(workspace_root, &overlay_dir)?;

        let target_file = overlay_dir.join(&proposal.rel_path);
        let original_content = fs::read_to_string(&target_file).unwrap_or_default();
        let orig_clones = count_clone_calls(&original_content);
        let new_clones = count_clone_calls(&proposal.new_content);
        let added_clones = new_clones.saturating_sub(orig_clones);
        let clone_penalty = added_clones > 0;

        if let Some(parent) = target_file.parent() {
            fs::create_dir_all(parent).map_err(|err| CompilerError::Io {
                path: parent.display().to_string(),
                message: err.to_string(),
            })?;
        }
        fs::write(&target_file, &proposal.new_content).map_err(|err| CompilerError::Io {
            path: target_file.display().to_string(),
            message: err.to_string(),
        })?;

        let start = Instant::now();
        let mut spec = if is_cargo_workspace {
            let mut s = CommandSpec::new(
                resolved.cargo_path.to_string_lossy().into_owned(),
                ["check", "--message-format=json"],
            );
            s.cwd = Some(overlay_dir.clone());
            s.env_set = resolved
                .env_overrides
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            s.env_set.push((
                "CARGO_TARGET_DIR".to_owned(),
                shared_target_dir.display().to_string(),
            ));
            s
        } else {
            let out_bin = shared_target_dir.join(format!("single-{idx}.rlib"));
            let edition = resolved
                .edition
                .map_or("2021", omni_rust_core::schema::Edition::as_str);
            let mut s = CommandSpec::new(
                resolved.rustc_path.to_string_lossy().into_owned(),
                [
                    "--edition".to_owned(),
                    edition.to_owned(),
                    "--error-format=json".to_owned(),
                    "--crate-type=lib".to_owned(),
                    "-o".to_owned(),
                    out_bin.display().to_string(),
                    target_file.display().to_string(),
                ],
            );
            s.env_set = resolved
                .env_overrides
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            s
        };
        spec.timeout_ms = 120_000;
        spec.max_output_bytes = 8 * 1024 * 1024;

        let out = runner.run(&spec)?;
        let compile_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);

        let mut diagnostics = parse_rustc_json_diagnostics(&out.stdout_lossy());
        if diagnostics.is_empty() {
            diagnostics = parse_rustc_json_diagnostics(&out.stderr_lossy());
        }

        let error_count = diagnostics.iter().filter(|d| d.level == "error").count();
        let warning_count = diagnostics.iter().filter(|d| d.level == "warning").count();
        let passed = !out.timed_out && out.success() && error_count == 0;

        clone_deltas.push(added_clones);
        candidates.push(SpeculativeCandidateV1 {
            id: proposal.id.clone(),
            description: proposal.description.clone(),
            patch_source: proposal.new_content.clone(),
            error_count,
            warning_count,
            clone_penalty,
            compile_ms,
            passed,
            diagnostics,
        });
    }

    let winner_id = candidates
        .iter()
        .enumerate()
        .filter(|(_, c)| c.passed)
        .min_by_key(|(i, c)| {
            (
                c.error_count,
                c.warning_count,
                clone_deltas.get(*i).copied().unwrap_or(usize::MAX),
                c.compile_ms,
                c.id.as_str(),
            )
        })
        .map(|(_, c)| c.id.clone());

    Ok(SpeculativePatchReportV1 {
        winner_id,
        candidates,
    })
}

fn validate_rel_path(rel_path: &str) -> Result<(), CompilerError> {
    let path = Path::new(rel_path);
    if rel_path.is_empty() || path.is_absolute() {
        return Err(CompilerError::InvalidInput {
            reason: format!("patch rel_path must be non-empty and relative: '{rel_path}'"),
        });
    }
    for comp in path.components() {
        if matches!(
            comp,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        ) {
            return Err(CompilerError::InvalidInput {
                reason: format!("patch rel_path escapes workspace root: '{rel_path}'"),
            });
        }
    }
    Ok(())
}

fn copy_minimal_workspace(src_root: &Path, dst_root: &Path) -> Result<(), CompilerError> {
    fs::create_dir_all(dst_root).map_err(|err| CompilerError::Io {
        path: dst_root.display().to_string(),
        message: err.to_string(),
    })?;

    let walker = WalkDir::new(src_root).into_iter().filter_entry(|entry| {
        if entry.depth() == 0 {
            return true;
        }
        let name = entry.file_name().to_str();
        !matches!(name, Some("target" | ".git" | ".hg" | ".svn"))
    });

    for entry in walker {
        let entry = entry.map_err(|err| CompilerError::Io {
            path: src_root.display().to_string(),
            message: err.to_string(),
        })?;
        let rel = entry
            .path()
            .strip_prefix(src_root)
            .map_err(|err| CompilerError::Io {
                path: entry.path().display().to_string(),
                message: err.to_string(),
            })?;
        if rel.as_os_str().is_empty() {
            continue;
        }
        let dst_path: PathBuf = dst_root.join(rel);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&dst_path).map_err(|err| CompilerError::Io {
                path: dst_path.display().to_string(),
                message: err.to_string(),
            })?;
        } else if entry.file_type().is_file() {
            if let Some(parent) = dst_path.parent() {
                fs::create_dir_all(parent).map_err(|err| CompilerError::Io {
                    path: parent.display().to_string(),
                    message: err.to_string(),
                })?;
            }
            fs::copy(entry.path(), &dst_path).map_err(|err| CompilerError::Io {
                path: dst_path.display().to_string(),
                message: err.to_string(),
            })?;
        }
    }

    Ok(())
}

/// Counts `.clone(` method calls outside line comments and string literals.
fn count_clone_calls(source: &str) -> usize {
    let mut count = 0usize;
    let mut in_block_comment = false;
    let mut in_string = false;

    for line in source.lines() {
        let bytes = line.as_bytes();
        let mut i = 0usize;
        let mut escaped = false;
        while i < bytes.len() {
            let b = bytes[i];
            if in_block_comment {
                if b == b'*' && bytes.get(i + 1) == Some(&b'/') {
                    in_block_comment = false;
                    i += 2;
                } else {
                    i += 1;
                }
                continue;
            }
            if in_string {
                if escaped {
                    escaped = false;
                } else if b == b'\\' {
                    escaped = true;
                } else if b == b'"' {
                    in_string = false;
                }
                i += 1;
                continue;
            }
            if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
                break;
            }
            if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
                in_block_comment = true;
                i += 2;
                continue;
            }
            if b == b'"' {
                in_string = true;
                i += 1;
                continue;
            }
            if line
                .get(i..)
                .is_some_and(|tail| tail.starts_with(".clone("))
            {
                count = count.saturating_add(1);
                i += ".clone(".len();
                continue;
            }
            i += 1;
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_clone_calls_ignoring_comments_and_strings() {
        let src = r#"
// a.clone() in comment
/* b.clone() in block comment */
fn f(s: &String) -> String {
    let _msg = "c.clone() in string";
    let t = s.clone();
    t.clone()
}
"#;
        assert_eq!(count_clone_calls(src), 2);
    }

    #[test]
    fn rejects_parent_traversal_rel_path() {
        assert!(validate_rel_path("../escape.rs").is_err());
        assert!(validate_rel_path("/etc/passwd").is_err());
        assert!(validate_rel_path("").is_err());
        assert!(validate_rel_path("src/lib.rs").is_ok());
    }
}
