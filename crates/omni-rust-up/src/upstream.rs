//! Deterministic line-based delta reducer (ddmin) and policy-locked Upstream Inbox packager.

use std::fs;
use std::path::Path;

use omni_rust_core::schema::UpstreamDraftV1;
use omni_rust_ports::{ClockPort, OsClock};
use serde::{Deserialize, Serialize};

use crate::OmniRustUpError;

/// Automated submission to upstream `rust-lang` repositories is unconditionally forbidden.
pub const AUTO_SUBMIT_FORBIDDEN: bool = true;

/// Authoritative upstream contribution policy governing drafts emitted by the Upstream Inbox.
pub const AI_POLICY_REFERENCE: &str = "rust-lang/rust LLM/AI Contribution Policy (August 2026)";

/// Output produced by [`reduce_rust_source`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReductionResult {
    /// Minimized Rust source text preserving the failure oracle (when baseline failed).
    pub reduced_source: String,
    /// Line count of the original input source.
    pub original_lines: usize,
    /// Line count of `reduced_source`.
    pub reduced_lines: usize,
    /// Total oracle invocations performed during minimization.
    pub iterations: usize,
    /// `true` if `fails` returned `true` on the baseline and on `reduced_source`.
    pub preserved_failure: bool,
}

/// Deterministic line-based delta debugging (`ddmin`) reducer for failing Rust source files.
///
/// Repeatedly removes contiguous line complements while preserving `fails(candidate) == true`,
/// refining chunk granularity from `2` up to `lines.len()` until a 1-minimal fixpoint is reached
/// or `max_iterations` oracle evaluations have been performed.
pub fn reduce_rust_source<F>(src: &str, max_iterations: usize, mut fails: F) -> ReductionResult
where
    F: FnMut(&str) -> bool,
{
    let mut lines: Vec<String> = src.lines().map(str::to_owned).collect();
    let original_lines = lines.len();

    if max_iterations == 0 {
        return ReductionResult {
            reduced_source: src.to_owned(),
            original_lines,
            reduced_lines: original_lines,
            iterations: 0,
            preserved_failure: false,
        };
    }

    let mut iterations = 1usize;
    if !fails(src) {
        return ReductionResult {
            reduced_source: src.to_owned(),
            original_lines,
            reduced_lines: original_lines,
            iterations,
            preserved_failure: false,
        };
    }

    let mut n = 2usize;
    while lines.len() >= 2 && iterations < max_iterations {
        let len = lines.len();
        let actual_n = n.min(len);
        let mut reduced_this_round = false;

        for chunk_idx in 0..actual_n {
            if iterations >= max_iterations {
                break;
            }
            let start = (chunk_idx * len) / actual_n;
            let end = ((chunk_idx + 1) * len) / actual_n;
            if start >= end {
                continue;
            }
            let candidate_lines: Vec<String> = lines[..start]
                .iter()
                .chain(lines[end..].iter())
                .cloned()
                .collect();
            if candidate_lines.is_empty() {
                continue;
            }
            let candidate = join_lines(&candidate_lines);
            iterations += 1;
            if fails(&candidate) {
                lines = candidate_lines;
                n = (actual_n.saturating_sub(1)).max(2);
                reduced_this_round = true;
                break;
            }
        }

        if !reduced_this_round {
            if actual_n >= len {
                break;
            }
            n = (actual_n.saturating_mul(2)).min(len);
        }
    }

    let reduced_source = join_lines(&lines);
    let reduced_lines = lines.len();

    ReductionResult {
        reduced_source,
        original_lines,
        reduced_lines,
        iterations,
        preserved_failure: true,
    }
}

fn join_lines(lines: &[String]) -> String {
    if lines.is_empty() {
        return String::new();
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Unconditionally refuses automated upstream submission in compliance with [`AI_POLICY_REFERENCE`].
pub fn reject_auto_submit() -> Result<(), OmniRustUpError> {
    if AUTO_SUBMIT_FORBIDDEN {
        return Err(OmniRustUpError::AutoSubmitForbidden {
            policy: AI_POLICY_REFERENCE,
        });
    }
    Ok(())
}

/// Packages a human-review-only draft inside `<inbox_root>/<id>/`.
///
/// Always writes all four files:
/// - `REPORT.md`
/// - `mcve.rs`
/// - `metadata.json` (`UpstreamDraftV1` with `auto_submit_allowed: false` and `human_signoff_required: true`)
/// - `ai_policy_checklist.md`
#[allow(clippy::too_many_arguments)]
pub fn package_upstream_draft(
    kind: &str,
    title: &str,
    summary: &str,
    mcve_src: &str,
    original_lines: usize,
    rustc_version: Option<String>,
    bisect_commit: Option<String>,
    inbox_root: &Path,
) -> Result<UpstreamDraftV1, OmniRustUpError> {
    let kind_trim = kind.trim();
    let title_trim = title.trim();
    let summary_trim = summary.trim();
    if kind_trim.is_empty() || title_trim.is_empty() || summary_trim.is_empty() {
        return Err(OmniRustUpError::InvalidInput {
            reason: "kind, title, and summary must be non-empty".to_owned(),
        });
    }
    if mcve_src.trim().is_empty() {
        return Err(OmniRustUpError::InvalidInput {
            reason: "mcve_src must be non-empty".to_owned(),
        });
    }

    let kind_slug = sanitize_slug(kind_trim);
    let mut hasher = blake3::Hasher::new();
    hasher.update(kind_trim.as_bytes());
    hasher.update(&[0]);
    hasher.update(title_trim.as_bytes());
    hasher.update(&[0]);
    hasher.update(mcve_src.as_bytes());
    let hash_hex = hasher.finalize().to_hex();
    let short_hash = &hash_hex[..12];
    let id = format!("{kind_slug}-{short_hash}");

    let draft_dir = inbox_root.join(&id);
    fs::create_dir_all(&draft_dir).map_err(|err| OmniRustUpError::Io {
        path: draft_dir.display().to_string(),
        message: err.to_string(),
    })?;

    let mcve_path = draft_dir.join("mcve.rs");
    let report_path = draft_dir.join("REPORT.md");
    let metadata_path = draft_dir.join("metadata.json");
    let checklist_path = draft_dir.join("ai_policy_checklist.md");

    let reduced_lines = mcve_src.lines().count();
    let created_at = OsClock::new().now_rfc3339();

    let draft = UpstreamDraftV1 {
        id: id.clone(),
        kind: kind_trim.to_owned(),
        title: title_trim.to_owned(),
        summary: summary_trim.to_owned(),
        auto_submit_allowed: !AUTO_SUBMIT_FORBIDDEN,
        ai_policy_reference: AI_POLICY_REFERENCE.to_owned(),
        human_signoff_required: true,
        bisect_commit: bisect_commit.clone(),
        rustc_version: rustc_version.clone(),
        original_lines,
        reduced_lines,
        mcve_path: mcve_path.display().to_string(),
        report_path: report_path.display().to_string(),
        created_at: created_at.clone(),
    };

    let report_md = render_report_md(&draft, mcve_src);
    let checklist_md = render_ai_policy_checklist_md(&draft);
    let metadata_json = serde_json::to_string_pretty(&draft)?;

    write_file_checked(&mcve_path, mcve_src.as_bytes())?;
    write_file_checked(&report_path, report_md.as_bytes())?;
    write_file_checked(&metadata_path, metadata_json.as_bytes())?;
    write_file_checked(&checklist_path, checklist_md.as_bytes())?;

    Ok(draft)
}

fn sanitize_slug(raw: &str) -> String {
    let mut slug = String::new();
    let mut last_dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !slug.is_empty() {
            slug.push('-');
            last_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        "draft".to_owned()
    } else {
        slug
    }
}

fn write_file_checked(path: &Path, bytes: &[u8]) -> Result<(), OmniRustUpError> {
    fs::write(path, bytes).map_err(|err| OmniRustUpError::Io {
        path: path.display().to_string(),
        message: err.to_string(),
    })
}

fn render_report_md(draft: &UpstreamDraftV1, mcve_src: &str) -> String {
    let rustc_line = draft.rustc_version.as_deref().unwrap_or("unknown");
    let bisect_line = draft.bisect_commit.as_deref().unwrap_or("not bisected");
    format!(
        "# Draft Upstream Report: {title}\n\n\
         - **Draft ID:** `{id}`\n\
         - **Kind:** `{kind}`\n\
         - **Created At:** `{created_at}`\n\
         - **Auto-Submit Allowed:** `false` (strictly forbidden)\n\
         - **Human Sign-Off Required:** `true`\n\
         - **Policy Reference:** {policy}\n\
         - **rustc Version:** `{rustc_line}`\n\
         - **Bisected Commit:** `{bisect_line}`\n\
         - **Lines:** `{orig}` -> `{red}`\n\n\
         ## Summary\n\n\
         {summary}\n\n\
         ## Minimized Reproduction (`mcve.rs`)\n\n\
         ```rust\n\
         {mcve}\n\
         ```\n",
        title = draft.title,
        id = draft.id,
        kind = draft.kind,
        created_at = draft.created_at,
        policy = draft.ai_policy_reference,
        orig = draft.original_lines,
        red = draft.reduced_lines,
        summary = draft.summary,
        mcve = mcve_src.trim_end(),
    )
}

fn render_ai_policy_checklist_md(draft: &UpstreamDraftV1) -> String {
    format!(
        "# AI Contribution Policy Checklist\n\n\
         - **Governing Policy:** {policy}\n\
         - **Draft ID:** `{id}`\n\
         - **Auto-Submit Allowed:** `false`\n\
         - **Human Sign-Off Required:** `true`\n\n\
         ## Mandatory Human Review Before Any Manual Filing\n\n\
         - [ ] A human maintainer personally ran `mcve.rs` and verified the exact failure.\n\
         - [ ] All proprietary names, secrets, local usernames, and absolute paths are scrubbed.\n\
         - [ ] The report discloses AI/tooling assistance per {policy}.\n\
         - [ ] Duplicate issues in `rust-lang/rust` were searched manually.\n\
         - [ ] A human author takes full responsibility for editing and submitting this report.\n",
        policy = draft.ai_policy_reference,
        id = draft.id,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_auto_submit_always_errors_with_august_2026_policy() {
        const {
            assert!(AUTO_SUBMIT_FORBIDDEN);
        }
        let err = reject_auto_submit().unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("August 2026"));
        assert!(msg.contains(AI_POLICY_REFERENCE));
    }

    #[test]
    fn ddmin_handles_non_failing_baseline() {
        let src = "fn main() {}\n";
        let res = reduce_rust_source(src, 10, |_| false);
        assert!(!res.preserved_failure);
        assert_eq!(res.original_lines, 1);
        assert_eq!(res.reduced_lines, 1);
        assert_eq!(res.iterations, 1);
    }

    #[test]
    fn ddmin_shrinks_synthetic_noise() {
        let mut lines = Vec::new();
        for i in 0..35 {
            lines.push(format!("// noise line {i}"));
        }
        lines.push("TRIGGER_BUG".to_owned());
        for i in 35..40 {
            lines.push(format!("// trailing noise {i}"));
        }
        let src = lines.join("\n");
        let res = reduce_rust_source(&src, 100, |cand| cand.contains("TRIGGER_BUG"));
        assert!(res.preserved_failure);
        assert_eq!(res.original_lines, 41);
        assert_eq!(res.reduced_lines, 1);
        assert!(res.reduced_source.contains("TRIGGER_BUG"));
    }

    #[test]
    fn package_draft_enforces_no_auto_submit_and_writes_four_files() {
        let dir = tempfile::tempdir().unwrap();
        let draft = package_upstream_draft(
            "diagnostics",
            "Sample E0308 mismatch",
            "Minimal test report for unit verification.",
            "fn main() {\n    let x: i32 = \"oops\";\n}\n",
            40,
            Some("rustc 1.100.0".to_owned()),
            None,
            dir.path(),
        )
        .unwrap();

        assert!(!draft.auto_submit_allowed);
        assert!(draft.human_signoff_required);
        assert_eq!(draft.ai_policy_reference, AI_POLICY_REFERENCE);
        let root = dir.path().join(&draft.id);
        for fname in [
            "REPORT.md",
            "mcve.rs",
            "metadata.json",
            "ai_policy_checklist.md",
        ] {
            assert!(root.join(fname).is_file(), "missing {fname}");
        }
    }
}
