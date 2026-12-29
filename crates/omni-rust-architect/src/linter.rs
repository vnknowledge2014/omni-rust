//! `syn` 2.x AST and `Cargo.toml` Design-as-Lints implementing rules `OR001`–`OR010`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::str::FromStr;

use omni_rust_core::schema::{ArchLintFindingV1, Edition, LintSeverity, RustVersion};
use omni_rust_core::version_catalog::{FeatureCompatStatus, check_feature_compat};
use proc_macro2::Span;
use serde::{Deserialize, Serialize};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{
    Attribute, BinOp, Expr, ExprAsync, ExprAwait, ExprCall, ExprClosure, ExprIf, ExprMacro,
    ExprMethodCall, ExprPath, ExprUnsafe, ExprWhile, Fields, GenericArgument, ImplItemFn, ItemEnum,
    ItemFn, ItemForeignMod, ItemImpl, ItemMod, ItemStruct, ItemTrait, Lit, Meta, Path as SynPath,
    PathArguments, Stmt, TraitItemFn, Type, TypeArray, TypePath, UseTree,
};
use thiserror::Error;
use walkdir::WalkDir;

/// Error returned by workspace architectural linting.
#[derive(Debug, Error)]
pub enum ArchitectError {
    /// Failed to read a file from the workspace.
    #[error("I/O error reading '{path}': {source}")]
    Io {
        /// File path that failed.
        path: PathBuf,
        /// Underlying I/O error.
        #[source]
        source: std::io::Error,
    },
    /// Failed to walk workspace directory entries.
    #[error("directory walk error: {0}")]
    Walk(#[from] walkdir::Error),
}

/// Counts of active and suppressed findings by severity.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LintSummary {
    /// Active (unsuppressed) error count.
    pub active_errors: usize,
    /// Active (unsuppressed) warning count.
    pub active_warns: usize,
    /// Active (unsuppressed) informational count.
    pub active_infos: usize,
    /// Findings annotated with `// omni-rust:allow(ORxxx)`.
    pub suppressed_count: usize,
}

/// Computes active vs suppressed severity totals for a slice of findings.
#[must_use]
pub fn summarize_findings(findings: &[ArchLintFindingV1]) -> LintSummary {
    let mut summary = LintSummary::default();
    for f in findings {
        if f.suppressed {
            summary.suppressed_count += 1;
            continue;
        }
        match f.severity {
            LintSeverity::Error => summary.active_errors += 1,
            LintSeverity::Warn => summary.active_warns += 1,
            LintSeverity::Info => summary.active_infos += 1,
        }
    }
    summary
}

/// Lints a single Rust source file for rules `OR001`–`OR008` and `OR010`.
#[must_use]
pub fn lint_source(
    file: &str,
    src: &str,
    crate_name: &str,
    msrv: RustVersion,
    edition: Edition,
) -> Vec<ArchLintFindingV1> {
    let parsed = match syn::parse_file(src) {
        Ok(ast) => ast,
        Err(_) => return Vec::new(),
    };

    let suppressions = parse_suppressions(src);
    let imports = collect_imports(&parsed);
    let file_hot = has_file_hot_marker(src, file);
    let is_test = is_test_file(file);
    let is_quarantine = is_quarantine_crate(crate_name);
    let is_core_crate = crate_name.ends_with("-core") || crate_name == "core";

    let mut visitor = AstLinter {
        file: file.to_owned(),
        msrv,
        edition,
        is_test_file: is_test,
        is_quarantine,
        is_core_crate,
        suppressions,
        imports,
        file_lines: src.lines().map(str::to_owned).collect(),
        hot_depth: usize::from(file_hot),
        async_depth: 0,
        test_depth: 0,
        in_awaited_call_span: None,
        findings: Vec::new(),
        seen_keys: BTreeSet::new(),
    };

    // Check crate-level inner attributes (`#![expect(...)]`, etc.).
    for attr in &parsed.attrs {
        visitor.check_attr(attr);
    }
    visitor.visit_file(&parsed);

    visitor.findings.sort_by(|a, b| {
        a.file
            .cmp(&b.file)
            .then_with(|| a.line.cmp(&b.line))
            .then_with(|| a.col.cmp(&b.col))
            .then_with(|| a.rule_id.cmp(&b.rule_id))
    });
    visitor.findings
}

/// Lints a crate's `Cargo.toml` for rule `OR009` (4-ring workspace layering violations).
#[must_use]
pub fn lint_cargo_toml(file: &str, toml_src: &str, crate_name: &str) -> Vec<ArchLintFindingV1> {
    if !crate_name.ends_with("-core") {
        return Vec::new();
    }
    let parsed: toml::Value = match toml::from_str(toml_src) {
        Ok(val) => val,
        Err(_) => return Vec::new(),
    };
    let suppressions = parse_suppressions(toml_src);
    let mut findings = Vec::new();

    if let Some(deps) = parsed.get("dependencies").and_then(toml::Value::as_table) {
        check_dep_table(
            file,
            toml_src,
            crate_name,
            deps,
            "[dependencies]",
            &suppressions,
            &mut findings,
        );
    }
    if let Some(bdeps) = parsed
        .get("build-dependencies")
        .and_then(toml::Value::as_table)
    {
        check_dep_table(
            file,
            toml_src,
            crate_name,
            bdeps,
            "[build-dependencies]",
            &suppressions,
            &mut findings,
        );
    }
    if let Some(targets) = parsed.get("target").and_then(toml::Value::as_table) {
        for (target_cfg, cfg_val) in targets {
            if let Some(deps) = cfg_val.get("dependencies").and_then(toml::Value::as_table) {
                let header = format!("[target.'{target_cfg}'.dependencies]");
                check_dep_table(
                    file,
                    toml_src,
                    crate_name,
                    deps,
                    &header,
                    &suppressions,
                    &mut findings,
                );
            }
        }
    }

    findings.sort_by(|a, b| {
        a.line
            .cmp(&b.line)
            .then_with(|| a.col.cmp(&b.col))
            .then_with(|| a.rule_id.cmp(&b.rule_id))
    });
    findings
}

/// Walks a Cargo workspace rooted at `root` and runs `OR001`–`OR010` over every crate.
///
/// # Errors
///
/// Returns [`ArchitectError::Io`] or [`ArchitectError::Walk`] if workspace manifests or
/// source files cannot be read.
pub fn lint_workspace(root: &Path) -> Result<Vec<ArchLintFindingV1>, ArchitectError> {
    let (ws_msrv, ws_edition) = read_workspace_defaults(root)?;
    let mut packages: Vec<PackageMeta> = Vec::new();
    let mut findings = Vec::new();

    for entry in WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| !is_ignored_dir(e.path(), root))
    {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }
        if entry.file_name() != "Cargo.toml" {
            continue;
        }
        let manifest_path = entry.path();
        let raw = fs::read_to_string(manifest_path).map_err(|source| ArchitectError::Io {
            path: manifest_path.to_path_buf(),
            source,
        })?;
        let Ok(doc) = toml::from_str::<toml::Value>(&raw) else {
            continue;
        };
        let Some(pkg) = doc.get("package").and_then(toml::Value::as_table) else {
            continue;
        };
        let Some(crate_name) = pkg.get("name").and_then(toml::Value::as_str) else {
            continue;
        };
        let msrv = resolve_pkg_msrv(pkg, ws_msrv);
        let edition = resolve_pkg_edition(pkg, ws_edition);
        let rel_manifest = relative_posix(root, manifest_path);
        findings.extend(lint_cargo_toml(&rel_manifest, &raw, crate_name));
        if let Some(dir) = manifest_path.parent() {
            packages.push(PackageMeta {
                dir: dir.to_path_buf(),
                name: crate_name.to_owned(),
                msrv,
                edition,
            });
        }
    }

    // Prefer deepest enclosing package directory when crates are nested.
    packages.sort_by_key(|a| std::cmp::Reverse(a.dir.components().count()));

    for entry in WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| !is_ignored_dir(e.path(), root))
    {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }
        if entry.path().extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let path = entry.path();
        let Some(pkg) = packages.iter().find(|p| path.starts_with(&p.dir)) else {
            continue;
        };
        let raw = fs::read_to_string(path).map_err(|source| ArchitectError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let rel_file = relative_posix(root, path);
        findings.extend(lint_source(
            &rel_file,
            &raw,
            &pkg.name,
            pkg.msrv,
            pkg.edition,
        ));
    }

    findings.sort_by(|a, b| {
        a.file
            .cmp(&b.file)
            .then_with(|| a.line.cmp(&b.line))
            .then_with(|| a.col.cmp(&b.col))
            .then_with(|| a.rule_id.cmp(&b.rule_id))
    });
    Ok(findings)
}

struct PackageMeta {
    dir: PathBuf,
    name: String,
    msrv: RustVersion,
    edition: Edition,
}

fn read_workspace_defaults(root: &Path) -> Result<(RustVersion, Edition), ArchitectError> {
    let default_msrv = RustVersion::new(1, 88, 0);
    let default_edition = Edition::E2024;
    let manifest = root.join("Cargo.toml");
    if !manifest.exists() {
        return Ok((default_msrv, default_edition));
    }
    let raw = fs::read_to_string(&manifest).map_err(|source| ArchitectError::Io {
        path: manifest,
        source,
    })?;
    let Ok(doc) = toml::from_str::<toml::Value>(&raw) else {
        return Ok((default_msrv, default_edition));
    };
    let ws_pkg = doc
        .get("workspace")
        .and_then(|w| w.get("package"))
        .and_then(toml::Value::as_table);
    let msrv = ws_pkg
        .and_then(|p| p.get("rust-version"))
        .and_then(toml::Value::as_str)
        .and_then(|s| RustVersion::from_str(s).ok())
        .unwrap_or(default_msrv);
    let edition = ws_pkg
        .and_then(|p| p.get("edition"))
        .and_then(toml::Value::as_str)
        .and_then(|s| Edition::from_str(s).ok())
        .unwrap_or(default_edition);
    Ok((msrv, edition))
}

fn resolve_pkg_msrv(
    pkg: &toml::map::Map<String, toml::Value>,
    ws_msrv: RustVersion,
) -> RustVersion {
    match pkg.get("rust-version") {
        Some(toml::Value::String(s)) => RustVersion::from_str(s).unwrap_or(ws_msrv),
        _ => ws_msrv,
    }
}

fn resolve_pkg_edition(pkg: &toml::map::Map<String, toml::Value>, ws_edition: Edition) -> Edition {
    match pkg.get("edition") {
        Some(toml::Value::String(s)) => Edition::from_str(s).unwrap_or(ws_edition),
        _ => ws_edition,
    }
}

fn is_ignored_dir(path: &Path, root: &Path) -> bool {
    if path == root {
        return false;
    }
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|name| matches!(name, "target" | ".git" | "node_modules"))
}

fn relative_posix(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    rel.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

fn is_quarantine_crate(crate_name: &str) -> bool {
    crate_name.contains("quarantine") || crate_name == "omni-rust-alloc-gate"
}

fn is_test_file(file: &str) -> bool {
    let path = Path::new(file);
    for comp in path.components() {
        if let Component::Normal(s) = comp
            && let Some(name) = s.to_str()
            && matches!(name, "tests" | "benches" | "examples")
        {
            return true;
        }
    }
    path.file_name()
        .and_then(|s| s.to_str())
        .is_some_and(|name| name.ends_with("_test.rs") || name.ends_with("_tests.rs"))
}

fn is_hot_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if lower == "hot"
        || lower == "hotpath"
        || lower.contains("hot_path")
        || lower.contains("hotpath")
    {
        return true;
    }
    lower.split('_').any(|tok| tok == "hot")
}

fn has_file_hot_marker(src: &str, file: &str) -> bool {
    if is_hot_name(
        Path::new(file)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(""),
    ) {
        return true;
    }
    // Only treat top-of-file comment directives (`// omni-rust:hot-path` / `//! omni-rust:hot-path`)
    // before the first code item as file-wide hot-path markers.
    for line in src.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("#![") {
            continue;
        }
        if trimmed.starts_with("//") {
            if trimmed.contains("omni-rust:hot-path") {
                return true;
            }
            continue;
        }
        break;
    }
    false
}

fn line_has_hot_marker(file_lines: &[String], line_1based: usize) -> bool {
    if line_1based == 0 {
        return false;
    }
    if let Some(cur) = file_lines.get(line_1based - 1)
        && let Some((_, comment)) = cur.split_once("//")
        && comment.contains("omni-rust:hot-path")
    {
        return true;
    }
    if line_1based < 2 {
        return false;
    }
    let mut idx = line_1based - 2;
    while let Some(prev) = file_lines.get(idx) {
        let trimmed = prev.trim();
        if trimmed.starts_with("//") {
            if trimmed.contains("omni-rust:hot-path") {
                return true;
            }
            if idx == 0 {
                break;
            }
            idx -= 1;
            continue;
        }
        if trimmed.starts_with("#[") {
            if idx == 0 {
                break;
            }
            idx -= 1;
            continue;
        }
        break;
    }
    false
}

/// Parses `// omni-rust:allow(OR003, OR006)` and `# omni-rust:allow(OR009)` annotations into a map from
/// 1-based target line number to the set of suppressed rule IDs.
fn parse_suppressions(src: &str) -> BTreeMap<usize, BTreeSet<String>> {
    let lines: Vec<&str> = src.lines().collect();
    let mut map: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();

    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        let is_comment_only = trimmed.starts_with("//")
            || (trimmed.starts_with('#')
                && !trimmed.starts_with("#[")
                && !trimmed.starts_with("#!["));
        let comment_slice = if is_comment_only {
            Some(trimmed)
        } else {
            line.split_once("//").map(|(_, c)| c).or_else(|| {
                line.split_once('#')
                    .and_then(|(pre, c)| (!pre.contains('"')).then_some(c))
            })
        };
        let Some(rules) = comment_slice.and_then(extract_allow_rules) else {
            continue;
        };
        let line_no = idx + 1;
        if is_comment_only {
            // Attach to the next non-blank, non-comment code line (and this line too).
            map.entry(line_no)
                .or_default()
                .extend(rules.iter().cloned());
            for (offset, next) in lines.iter().enumerate().skip(idx + 1) {
                let nt = next.trim();
                if nt.is_empty()
                    || nt.starts_with("//")
                    || nt.starts_with("#[")
                    || nt.starts_with('#')
                {
                    map.entry(offset + 1)
                        .or_default()
                        .extend(rules.iter().cloned());
                    continue;
                }
                map.entry(offset + 1).or_default().extend(rules);
                break;
            }
        } else {
            // Trailing inline comment suppresses the same line.
            map.entry(line_no).or_default().extend(rules);
        }
    }

    map
}

fn extract_allow_rules(line: &str) -> Option<Vec<String>> {
    let marker = "omni-rust:allow(";
    let mut found = Vec::new();
    let mut rest = line;
    while let Some(pos) = rest.find(marker) {
        let after = &rest[pos + marker.len()..];
        let Some(end) = after.find(')') else {
            break;
        };
        let inner = &after[..end];
        for tok in inner.split([',', ' ', '\t']) {
            let rule = tok.trim().to_ascii_uppercase();
            if rule.starts_with("OR")
                && rule.len() >= 5
                && rule[2..].bytes().all(|b| b.is_ascii_digit())
            {
                found.push(rule);
            }
        }
        rest = &after[end + 1..];
    }
    if found.is_empty() { None } else { Some(found) }
}

fn check_dep_table(
    file: &str,
    toml_src: &str,
    crate_name: &str,
    deps: &toml::map::Map<String, toml::Value>,
    section_header: &str,
    suppressions: &BTreeMap<usize, BTreeSet<String>>,
    findings: &mut Vec<ArchLintFindingV1>,
) {
    for dep_name in deps.keys() {
        if !is_forbidden_core_dep(dep_name) {
            continue;
        }
        let (line, col) = find_toml_dep_position(toml_src, section_header, dep_name);
        let suppressed = suppressions.get(&line).is_some_and(|s| s.contains("OR009"));
        findings.push(ArchLintFindingV1 {
            rule_id: "OR009".to_owned(),
            severity: LintSeverity::Error,
            file: file.to_owned(),
            line,
            col,
            message: format!(
                "4-ring layering violation: '{crate_name}' ({section_header}) depends on forbidden runtime/adapter crate '{dep_name}'."
            ),
            remediation: "Keep *-core crates pure; move runtime and adapter dependencies into Ring 3 (*-adapter or *-cli) behind Ring 1 port traits.".to_owned(),
            suppressed,
        });
    }
}

fn is_forbidden_core_dep(dep_name: &str) -> bool {
    matches!(dep_name, "tokio" | "reqwest" | "axum" | "tonic") || dep_name.contains("-adapter")
}

fn find_toml_dep_position(toml_src: &str, section_header: &str, dep_name: &str) -> (usize, usize) {
    let mut in_section = false;
    let normalized_header = section_header.trim();
    for (idx, line) in toml_src.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_section = trimmed == normalized_header
                || (normalized_header.starts_with("[target.")
                    && trimmed.starts_with("[target.")
                    && trimmed.ends_with(".dependencies]"));
            continue;
        }
        if !in_section {
            continue;
        }
        if let Some((lhs, _)) = line.split_once('=') {
            let key = lhs.trim().trim_matches('"').trim_matches('\'');
            if key == dep_name {
                let col = line.find(dep_name).map_or(1, |c| c + 1);
                return (idx + 1, col);
            }
        }
    }
    (1, 1)
}

#[derive(Default)]
struct ImportInfo {
    std_fs_imported: bool,
    std_fs_aliases: BTreeSet<String>,
    std_net_imported: bool,
    std_process_imported: bool,
    std_thread_sleep_imported: bool,
    std_thread_imported: bool,
    std_mpsc_imported: bool,
    std_mpsc_channel_imported: bool,
    tokio_mpsc_imported: bool,
    tokio_fs_imported: bool,
    crossbeam_channel_imported: bool,
    crossbeam_unbounded_imported: bool,
    flume_imported: bool,
}

fn collect_imports(file: &syn::File) -> ImportInfo {
    let mut info = ImportInfo::default();
    let mut collector = ImportCollector { info: &mut info };
    collector.visit_file(file);
    info
}

struct ImportCollector<'a> {
    info: &'a mut ImportInfo,
}

impl<'ast> Visit<'ast> for ImportCollector<'_> {
    fn visit_item_mod(&mut self, node: &'ast ItemMod) {
        if is_cfg_test(&node.attrs) {
            return;
        }
        visit::visit_item_mod(self, node);
    }

    fn visit_item_use(&mut self, node: &'ast syn::ItemUse) {
        if is_cfg_test(&node.attrs) {
            return;
        }
        let mut prefix = Vec::new();
        walk_use_tree(&node.tree, &mut prefix, self.info);
    }
}

fn walk_use_tree(tree: &UseTree, prefix: &mut Vec<String>, info: &mut ImportInfo) {
    match tree {
        UseTree::Path(p) => {
            prefix.push(p.ident.to_string());
            walk_use_tree(&p.tree, prefix, info);
            prefix.pop();
        }
        UseTree::Group(g) => {
            for item in &g.items {
                walk_use_tree(item, prefix, info);
            }
        }
        UseTree::Name(n) => {
            prefix.push(n.ident.to_string());
            record_import(prefix, None, info);
            prefix.pop();
        }
        UseTree::Rename(r) => {
            prefix.push(r.ident.to_string());
            record_import(prefix, Some(r.rename.to_string()), info);
            prefix.pop();
        }
        UseTree::Glob(_) => {
            record_import(prefix, None, info);
        }
    }
}

fn record_import(segs: &[String], alias: Option<String>, info: &mut ImportInfo) {
    let joined = segs.join("::");
    if joined == "std::fs" || joined.starts_with("std::fs::") {
        info.std_fs_imported = true;
        if let Some(a) = alias {
            info.std_fs_aliases.insert(a);
        } else if segs.len() >= 3
            && let Some(last) = segs.last()
        {
            info.std_fs_aliases.insert(last.clone());
        }
    }
    if joined == "std::net" || joined.starts_with("std::net::") {
        info.std_net_imported = true;
    }
    if joined == "std::process" || joined.starts_with("std::process::") {
        info.std_process_imported = true;
    }
    if joined == "std::thread" {
        info.std_thread_imported = true;
    }
    if joined == "std::thread::sleep" {
        info.std_thread_sleep_imported = true;
    }
    if joined == "std::sync::mpsc" || joined.starts_with("std::sync::mpsc::") {
        info.std_mpsc_imported = true;
    }
    if joined == "std::sync::mpsc::channel" {
        info.std_mpsc_channel_imported = true;
    }
    if joined == "tokio::sync::mpsc" || joined.starts_with("tokio::sync::mpsc::") {
        info.tokio_mpsc_imported = true;
    }
    if joined == "tokio::fs" || joined.starts_with("tokio::fs::") {
        info.tokio_fs_imported = true;
    }
    if joined == "crossbeam_channel"
        || joined.starts_with("crossbeam_channel::")
        || joined == "crossbeam::channel"
        || joined.starts_with("crossbeam::channel::")
    {
        info.crossbeam_channel_imported = true;
    }
    if joined == "crossbeam_channel::unbounded" || joined == "crossbeam::channel::unbounded" {
        info.crossbeam_unbounded_imported = true;
    }
    if joined == "flume" || joined.starts_with("flume::") {
        info.flume_imported = true;
    }
}

struct AstLinter {
    file: String,
    msrv: RustVersion,
    edition: Edition,
    is_test_file: bool,
    is_quarantine: bool,
    is_core_crate: bool,
    suppressions: BTreeMap<usize, BTreeSet<String>>,
    imports: ImportInfo,
    file_lines: Vec<String>,
    hot_depth: usize,
    async_depth: usize,
    test_depth: usize,
    in_awaited_call_span: Option<(usize, usize)>,
    findings: Vec<ArchLintFindingV1>,
    seen_keys: BTreeSet<(String, usize, usize)>,
}

impl AstLinter {
    fn emit(
        &mut self,
        rule_id: &str,
        severity: LintSeverity,
        span: Span,
        message: String,
        remediation: &str,
    ) {
        let start = span.start();
        let line = start.line.max(1);
        let col = start.column + 1;
        let key = (rule_id.to_owned(), line, col);
        if !self.seen_keys.insert(key) {
            return;
        }
        let suppressed = self
            .suppressions
            .get(&line)
            .is_some_and(|rules| rules.contains(rule_id));
        self.findings.push(ArchLintFindingV1 {
            rule_id: rule_id.to_owned(),
            severity,
            file: self.file.clone(),
            line,
            col,
            message,
            remediation: remediation.to_owned(),
            suppressed,
        });
    }

    fn check_attr(&mut self, attr: &Attribute) {
        let path_str = path_to_string(attr.path());
        if path_str == "expect" {
            self.check_version_feature(
                "expect_lint_attr",
                attr.span(),
                "#[expect(lint)] attribute",
                "Use #[allow(lint)] when MSRV < 1.81, or bump workspace rust-version to >= 1.81.",
            );
        }
        if path_str == "unsafe"
            && let Meta::List(list) = &attr.meta
        {
            let tokens = list.tokens.to_string();
            let first = tokens.split('(').next().unwrap_or("").trim();
            if matches!(first, "no_mangle" | "export_name" | "link_section") {
                self.check_version_feature(
                    "unsafe_no_mangle",
                    attr.span(),
                    &format!("#[unsafe({first})] attribute"),
                    "Use Edition 2024 with rustc >= 1.85, or use legacy attribute form on older baselines.",
                );
            }
        }
    }

    fn check_version_feature(
        &mut self,
        feature_id: &str,
        span: Span,
        label: &str,
        remediation: &str,
    ) {
        let status = check_feature_compat(feature_id, self.msrv, self.edition);
        let msg = match status {
            FeatureCompatStatus::Available | FeatureCompatStatus::UnknownFeature => return,
            FeatureCompatStatus::NeedsNewerRustc { required, current } => {
                format!("{label} requires rustc >= {required}, but target MSRV is {current}.")
            }
            FeatureCompatStatus::NeedsEdition { required, current } => {
                format!("{label} requires Edition {required}, but target edition is {current}.")
            }
            FeatureCompatStatus::NeedsBoth {
                required_rustc,
                current_rustc,
                required_edition,
                current_edition,
            } => format!(
                "{label} requires rustc >= {required_rustc} and Edition {required_edition} (target is {current_rustc} / {current_edition})."
            ),
        };
        self.emit("OR008", LintSeverity::Error, span, msg, remediation);
    }

    fn check_path_features(&mut self, path: &SynPath) {
        let segs: Vec<String> = path.segments.iter().map(|s| s.ident.to_string()).collect();
        let joined = segs.join("::");
        let last = segs.last().map(String::as_str).unwrap_or("");

        // OR002: LinkedList usage.
        if last == "LinkedList" {
            self.emit(
                "OR002",
                LintSeverity::Warn,
                path.span(),
                format!("LinkedList usage detected ('{joined}')."),
                "Replace std::collections::LinkedList with Vec<T> or VecDeque<T> for cache locality and zero per-node heap overhead.",
            );
        }

        // OR008: LazyLock / OnceLock compatibility.
        if last == "LazyLock" {
            self.check_version_feature(
                "lazy_lock",
                path.span(),
                "std::sync::LazyLock",
                "Bump MSRV to >= 1.80 or use once_cell::sync::Lazy / std::sync::OnceLock.",
            );
        } else if last == "OnceLock" {
            self.check_version_feature(
                "once_lock",
                path.span(),
                "std::sync::OnceLock",
                "Bump MSRV to >= 1.70 or use once_cell::sync::OnceCell.",
            );
        }

        // OR007: Ambient I/O inside *-core crates.
        if self.is_core_crate && self.test_depth == 0 && !self.is_test_file {
            self.check_ambient_io_path(&segs, path.span());
        }
    }

    fn check_ambient_io_path(&mut self, segs: &[String], span: Span) {
        let joined = segs.join("::");
        let is_std_fs = (segs.len() >= 2 && segs[0] == "std" && segs[1] == "fs")
            || (segs.len() >= 2 && segs[0] == "fs" && self.imports.std_fs_imported);
        let is_std_net = (segs.len() >= 2 && segs[0] == "std" && segs[1] == "net")
            || (segs.len() >= 2 && segs[0] == "net" && self.imports.std_net_imported);
        let is_std_process = (segs.len() >= 2 && segs[0] == "std" && segs[1] == "process")
            || (segs.len() >= 2 && segs[0] == "process" && self.imports.std_process_imported);
        let is_system_time_now = joined.ends_with("SystemTime::now");

        if is_std_fs || is_std_net || is_std_process || is_system_time_now {
            self.emit(
                "OR007",
                LintSeverity::Error,
                span,
                format!("Direct ambient I/O or wall-clock call '{joined}' inside core crate."),
                "Keep *-core crates pure; inject ClockPort, FsPort, or ProcessPort traits from Ring 1 instead.",
            );
        }
    }

    fn check_fn_hot_clones(&mut self, block: &syn::Block, fn_name: &str) {
        if self.hot_depth == 0 || self.test_depth > 0 || self.is_test_file {
            return;
        }
        let mut counter = CloneCounter::default();
        counter.visit_block(block);
        if counter.count >= 3 {
            let span = counter.third_span.unwrap_or_else(|| block.span());
            self.emit(
                "OR004",
                LintSeverity::Warn,
                span,
                format!(
                    "Excessive .clone() ({} calls) inside hot-path function '{fn_name}'.",
                    counter.count
                ),
                "Borrow via slices/&str, use Cow<'a, T>, or pass typed arena indices instead of cloning on hot paths.",
            );
        }
    }

    fn check_async_blocking_call(&mut self, path: &SynPath) {
        if self.async_depth == 0 || self.test_depth > 0 || self.is_test_file {
            return;
        }
        let segs: Vec<String> = path.segments.iter().map(|s| s.ident.to_string()).collect();
        let joined = segs.join("::");
        let is_std_fs = (segs.len() >= 3 && segs[0] == "std" && segs[1] == "fs")
            || (segs.len() >= 2
                && segs[0] == "fs"
                && self.imports.std_fs_imported
                && !self.imports.tokio_fs_imported)
            || (segs.len() == 1 && self.imports.std_fs_aliases.contains(&segs[0]));
        let is_sleep = joined == "std::thread::sleep"
            || (segs.len() == 2
                && segs[0] == "thread"
                && segs[1] == "sleep"
                && self.imports.std_thread_imported)
            || (segs.len() == 1 && segs[0] == "sleep" && self.imports.std_thread_sleep_imported);
        let is_std_mutex_lock =
            joined == "std::sync::Mutex::lock" || joined == "parking_lot::Mutex::lock";

        if is_std_fs || is_sleep || is_std_mutex_lock {
            self.emit(
                "OR001",
                LintSeverity::Error,
                path.span(),
                format!("Blocking call '{joined}' inside async context."),
                "Replace with non-blocking async equivalents (tokio::fs / tokio::time::sleep / bounded actor) or wrap in spawn_blocking.",
            );
        }
    }

    fn check_unbounded_channel(&mut self, path: &SynPath) {
        let segs: Vec<String> = path.segments.iter().map(|s| s.ident.to_string()).collect();
        let joined = segs.join("::");
        let last = segs.last().map(String::as_str).unwrap_or("");

        let is_unbounded = last == "unbounded_channel"
            || (last == "unbounded"
                && (joined.contains("crossbeam")
                    || joined.contains("channel")
                    || joined.contains("flume")
                    || joined.contains("futures")
                    || (segs.len() == 1
                        && (self.imports.crossbeam_unbounded_imported
                            || self.imports.flume_imported))
                    || (segs.len() == 2
                        && segs[0] == "channel"
                        && self.imports.crossbeam_channel_imported)))
            || joined == "std::sync::mpsc::channel"
            || (segs.len() == 2
                && segs[0] == "mpsc"
                && segs[1] == "channel"
                && self.imports.std_mpsc_imported
                && !self.imports.tokio_mpsc_imported)
            || (segs.len() == 1
                && segs[0] == "channel"
                && self.imports.std_mpsc_channel_imported
                && !self.imports.tokio_mpsc_imported);

        if is_unbounded {
            self.emit(
                "OR003",
                LintSeverity::Warn,
                path.span(),
                format!("Unbounded channel constructor '{joined}' lacks backpressure."),
                "Use bounded channels (tokio::sync::mpsc::channel(cap), std::sync::mpsc::sync_channel(cap), or crossbeam_channel::bounded(cap)).",
            );
        }
    }

    fn check_let_chain(&mut self, cond: &Expr) {
        if let Expr::Binary(bin) = cond
            && matches!(bin.op, BinOp::And(_))
            && expr_contains_let_in_and_chain(cond)
        {
            self.check_version_feature(
                "let_chains",
                cond.span(),
                "let chains in if/while",
                "Bump MSRV to >= 1.88 with Edition 2024, or rewrite as nested if-let statements.",
            );
        }
    }
}

impl<'ast> Visit<'ast> for AstLinter {
    fn visit_item_mod(&mut self, node: &'ast ItemMod) {
        if is_cfg_test(&node.attrs) {
            return;
        }
        for attr in &node.attrs {
            self.check_attr(attr);
        }
        let entered_hot = is_hot_name(&node.ident.to_string())
            || line_has_hot_marker(&self.file_lines, node.ident.span().start().line);
        if entered_hot {
            self.hot_depth += 1;
        }
        visit::visit_item_mod(self, node);
        if entered_hot {
            self.hot_depth -= 1;
        }
    }

    fn visit_item_use(&mut self, node: &'ast syn::ItemUse) {
        if is_cfg_test(&node.attrs) {
            return;
        }
        for attr in &node.attrs {
            self.check_attr(attr);
        }
        let mut prefix = Vec::new();
        self.visit_use_tree_paths(&node.tree, &mut prefix, node.span());
    }

    fn visit_item_fn(&mut self, node: &'ast ItemFn) {
        if is_cfg_test(&node.attrs) || is_test_attr(&node.attrs) {
            return;
        }
        for attr in &node.attrs {
            self.check_attr(attr);
        }
        if !self.is_quarantine && node.sig.unsafety.is_some() {
            self.emit(
                "OR005",
                LintSeverity::Error,
                node.sig.fn_token.span(),
                format!("unsafe fn '{}' outside quarantine crate.", node.sig.ident),
                "Enforce #![forbid(unsafe_code)] in Rings 0-2 and isolate any required unsafe in a *-quarantine crate.",
            );
        }
        let entered_hot = is_hot_name(&node.sig.ident.to_string())
            || line_has_hot_marker(&self.file_lines, node.sig.fn_token.span().start().line);
        let prev_async = self.async_depth;
        self.async_depth = usize::from(node.sig.asyncness.is_some());
        if entered_hot {
            self.hot_depth += 1;
        }
        self.check_fn_hot_clones(&node.block, &node.sig.ident.to_string());
        visit::visit_item_fn(self, node);
        if entered_hot {
            self.hot_depth -= 1;
        }
        self.async_depth = prev_async;
    }

    fn visit_impl_item_fn(&mut self, node: &'ast ImplItemFn) {
        if is_cfg_test(&node.attrs) || is_test_attr(&node.attrs) {
            return;
        }
        for attr in &node.attrs {
            self.check_attr(attr);
        }
        if !self.is_quarantine && node.sig.unsafety.is_some() {
            self.emit(
                "OR005",
                LintSeverity::Error,
                node.sig.fn_token.span(),
                format!("unsafe method '{}' outside quarantine crate.", node.sig.ident),
                "Isolate unsafe methods inside a dedicated *-quarantine crate with safety invariants documented and audited.",
            );
        }
        let entered_hot = is_hot_name(&node.sig.ident.to_string())
            || line_has_hot_marker(&self.file_lines, node.sig.fn_token.span().start().line);
        let prev_async = self.async_depth;
        self.async_depth = usize::from(node.sig.asyncness.is_some());
        if entered_hot {
            self.hot_depth += 1;
        }
        self.check_fn_hot_clones(&node.block, &node.sig.ident.to_string());
        visit::visit_impl_item_fn(self, node);
        if entered_hot {
            self.hot_depth -= 1;
        }
        self.async_depth = prev_async;
    }

    fn visit_trait_item_fn(&mut self, node: &'ast TraitItemFn) {
        if is_cfg_test(&node.attrs) {
            return;
        }
        for attr in &node.attrs {
            self.check_attr(attr);
        }
        if !self.is_quarantine && node.sig.unsafety.is_some() {
            self.emit(
                "OR005",
                LintSeverity::Error,
                node.sig.fn_token.span(),
                format!(
                    "unsafe trait fn '{}' outside quarantine crate.",
                    node.sig.ident
                ),
                "Isolate unsafe trait APIs inside a dedicated *-quarantine crate.",
            );
        }
        let prev_async = self.async_depth;
        if node.default.is_some() {
            self.async_depth = usize::from(node.sig.asyncness.is_some());
        }
        visit::visit_trait_item_fn(self, node);
        self.async_depth = prev_async;
    }

    fn visit_item_impl(&mut self, node: &'ast ItemImpl) {
        if is_cfg_test(&node.attrs) {
            return;
        }
        for attr in &node.attrs {
            self.check_attr(attr);
        }
        if !self.is_quarantine && node.unsafety.is_some() {
            self.emit(
                "OR005",
                LintSeverity::Error,
                node.impl_token.span(),
                "unsafe impl outside quarantine crate.".to_owned(),
                "Confine unsafe trait implementations to a *-quarantine crate audited with Miri/Kani.",
            );
        }
        visit::visit_item_impl(self, node);
    }

    fn visit_item_trait(&mut self, node: &'ast ItemTrait) {
        if is_cfg_test(&node.attrs) {
            return;
        }
        for attr in &node.attrs {
            self.check_attr(attr);
        }
        if !self.is_quarantine && node.unsafety.is_some() {
            self.emit(
                "OR005",
                LintSeverity::Error,
                node.trait_token.span(),
                format!("unsafe trait '{}' outside quarantine crate.", node.ident),
                "Confine unsafe traits to a *-quarantine crate.",
            );
        }
        visit::visit_item_trait(self, node);
    }

    fn visit_item_foreign_mod(&mut self, node: &'ast ItemForeignMod) {
        if is_cfg_test(&node.attrs) {
            return;
        }
        for attr in &node.attrs {
            self.check_attr(attr);
        }
        if !self.is_quarantine && node.unsafety.is_some() {
            self.emit(
                "OR005",
                LintSeverity::Error,
                node.span(),
                "unsafe extern block outside quarantine crate.".to_owned(),
                "Move foreign ABI bindings into a dedicated *-quarantine crate.",
            );
        }
        visit::visit_item_foreign_mod(self, node);
    }

    fn visit_item_enum(&mut self, node: &'ast ItemEnum) {
        if is_cfg_test(&node.attrs) {
            return;
        }
        for attr in &node.attrs {
            self.check_attr(attr);
        }
        if node.variants.len() >= 2 {
            let has_small = node
                .variants
                .iter()
                .any(|v| v.fields.len() <= 1 && !variant_has_large_array(&v.fields));
            if has_small {
                for variant in &node.variants {
                    let large_arr = variant_has_large_array(&variant.fields);
                    let many_fields = variant.fields.len() >= 7;
                    if large_arr || many_fields {
                        let reason = if large_arr {
                            format!(
                                "enum variant '{}::{}' embeds an unboxed large array (>= 128 elements) alongside small variants.",
                                node.ident, variant.ident
                            )
                        } else {
                            format!(
                                "enum variant '{}::{}' has {} unboxed fields alongside small variants.",
                                node.ident,
                                variant.ident,
                                variant.fields.len()
                            )
                        };
                        self.emit(
                            "OR010",
                            LintSeverity::Warn,
                            variant.ident.span(),
                            reason,
                            "Box the large variant payload (Box<Payload>) or store it in an indexed arena to shrink enum size.",
                        );
                    }
                }
            }
        }
        visit::visit_item_enum(self, node);
    }

    fn visit_item_struct(&mut self, node: &'ast ItemStruct) {
        if is_cfg_test(&node.attrs) {
            return;
        }
        for attr in &node.attrs {
            self.check_attr(attr);
        }
        if let Some((current_pad, optimal_pad)) = estimate_struct_padding_waste(&node.fields)
            && current_pad >= 12
            && current_pad > optimal_pad
        {
            self.emit(
                "OR010",
                LintSeverity::Warn,
                node.ident.span(),
                format!(
                    "struct '{}' has estimated {current_pad} bytes of field-alignment padding ({} bytes recoverable by reordering largest-to-smallest).",
                    node.ident,
                    current_pad - optimal_pad
                ),
                "Reorder struct fields from largest alignment to smallest (e.g., u64/usize before u32 before u16/u8/bool).",
            );
        }
        visit::visit_item_struct(self, node);
    }

    fn visit_expr_unsafe(&mut self, node: &'ast ExprUnsafe) {
        if !self.is_quarantine && self.test_depth == 0 {
            self.emit(
                "OR005",
                LintSeverity::Error,
                node.unsafe_token.span(),
                "unsafe block outside quarantine crate.".to_owned(),
                "Enforce #![forbid(unsafe_code)] in Rings 0-2 and confine unsafe blocks to a *-quarantine crate.",
            );
        }
        visit::visit_expr_unsafe(self, node);
    }

    fn visit_expr_async(&mut self, node: &'ast ExprAsync) {
        self.async_depth += 1;
        visit::visit_expr_async(self, node);
        self.async_depth -= 1;
    }

    fn visit_expr_closure(&mut self, node: &'ast ExprClosure) {
        let prev_async = self.async_depth;
        if node.asyncness.is_some() {
            self.async_depth += 1;
        } else {
            // Non-async closures (e.g., tokio::task::spawn_blocking(|| ...)) run synchronously.
            self.async_depth = 0;
        }
        visit::visit_expr_closure(self, node);
        self.async_depth = prev_async;
    }

    fn visit_expr_await(&mut self, node: &'ast ExprAwait) {
        let prev = self.in_awaited_call_span;
        let span = match node.base.as_ref() {
            Expr::MethodCall(m) => m.method.span(),
            other => other.span(),
        };
        let s = span.start();
        self.in_awaited_call_span = Some((s.line, s.column));
        visit::visit_expr_await(self, node);
        self.in_awaited_call_span = prev;
    }

    fn visit_expr_call(&mut self, node: &'ast ExprCall) {
        if let Expr::Path(ep) = node.func.as_ref() {
            self.check_async_blocking_call(&ep.path);
            self.check_unbounded_channel(&ep.path);
        }
        visit::visit_expr_call(self, node);
    }

    fn visit_expr_method_call(&mut self, node: &'ast ExprMethodCall) {
        let method = node.method.to_string();
        // OR001: un-awaited `.lock()` inside async context.
        if self.async_depth > 0
            && self.test_depth == 0
            && !self.is_test_file
            && method == "lock"
            && node.args.is_empty()
        {
            let s = node.method.span().start();
            let is_awaited = self.in_awaited_call_span == Some((s.line, s.column));
            if !is_awaited {
                self.emit(
                    "OR001",
                    LintSeverity::Error,
                    node.method.span(),
                    "Synchronous .lock() call inside async context.".to_owned(),
                    "Avoid holding std::sync::Mutex across .await; use a bounded-channel actor or tokio::sync::Mutex::lock().await.",
                );
            }
        }

        // OR006: .unwrap() / .expect() in non-test production code.
        if self.test_depth == 0 && !self.is_test_file {
            if method == "unwrap" && node.args.is_empty() {
                self.emit(
                    "OR006",
                    LintSeverity::Error,
                    node.method.span(),
                    ".unwrap() in production code may panic.".to_owned(),
                    "Propagate errors with '?' or handle None/Err explicitly with match / unwrap_or / ok_or.",
                );
            } else if method == "expect" && node.args.len() == 1 {
                self.emit(
                    "OR006",
                    LintSeverity::Error,
                    node.method.span(),
                    ".expect() in production code may panic.".to_owned(),
                    "Return Result with a typed error (thiserror) instead of panicking in non-test code.",
                );
            }
        }

        visit::visit_expr_method_call(self, node);
    }

    fn visit_expr_macro(&mut self, node: &'ast ExprMacro) {
        if self.test_depth == 0
            && !self.is_test_file
            && node
                .mac
                .path
                .segments
                .last()
                .is_some_and(|s| s.ident == "panic")
        {
            self.emit(
                "OR006",
                LintSeverity::Error,
                node.mac.path.span(),
                "panic!() in production code.".to_owned(),
                "Return a recoverable Result error instead of aborting via panic!().",
            );
        }
        visit::visit_expr_macro(self, node);
    }

    fn visit_stmt(&mut self, node: &'ast Stmt) {
        if let Stmt::Macro(sm) = node
            && self.test_depth == 0
            && !self.is_test_file
            && sm
                .mac
                .path
                .segments
                .last()
                .is_some_and(|s| s.ident == "panic")
        {
            self.emit(
                "OR006",
                LintSeverity::Error,
                sm.mac.path.span(),
                "panic!() statement in production code.".to_owned(),
                "Return a recoverable Result error instead of panicking.",
            );
        }
        visit::visit_stmt(self, node);
    }

    fn visit_expr_if(&mut self, node: &'ast ExprIf) {
        self.check_let_chain(&node.cond);
        visit::visit_expr_if(self, node);
    }

    fn visit_expr_while(&mut self, node: &'ast ExprWhile) {
        self.check_let_chain(&node.cond);
        visit::visit_expr_while(self, node);
    }

    fn visit_expr_path(&mut self, node: &'ast ExprPath) {
        self.check_path_features(&node.path);
        visit::visit_expr_path(self, node);
    }

    fn visit_type_path(&mut self, node: &'ast TypePath) {
        self.check_path_features(&node.path);
        if self.hot_depth > 0
            && self.test_depth == 0
            && !self.is_test_file
            && let Some(desc) = detect_rc_refcell_or_arc_mutex(&node.path)
        {
            self.emit(
                "OR004",
                LintSeverity::Warn,
                node.path.span(),
                format!("Shared mutable smart pointer '{desc}' in hot-path scope."),
                "Replace Rc<RefCell<_>> / Arc<Mutex<_>> with arena/index handles or single-writer ownership in hot loops.",
            );
        }
        visit::visit_type_path(self, node);
    }
}

impl AstLinter {
    fn visit_use_tree_paths(
        &mut self,
        tree: &UseTree,
        prefix: &mut Vec<String>,
        fallback_span: Span,
    ) {
        match tree {
            UseTree::Path(p) => {
                prefix.push(p.ident.to_string());
                self.visit_use_tree_paths(&p.tree, prefix, p.ident.span());
                prefix.pop();
            }
            UseTree::Group(g) => {
                for item in &g.items {
                    self.visit_use_tree_paths(item, prefix, fallback_span);
                }
            }
            UseTree::Name(n) => {
                prefix.push(n.ident.to_string());
                self.check_use_import(prefix, n.ident.span());
                prefix.pop();
            }
            UseTree::Rename(r) => {
                prefix.push(r.ident.to_string());
                self.check_use_import(prefix, r.ident.span());
                prefix.pop();
            }
            UseTree::Glob(_) => {
                self.check_use_import(prefix, fallback_span);
            }
        }
    }

    fn check_use_import(&mut self, segs: &[String], span: Span) {
        let joined = segs.join("::");
        let last = segs.last().map(String::as_str).unwrap_or("");
        if last == "LinkedList" {
            self.emit(
                "OR002",
                LintSeverity::Warn,
                span,
                format!("LinkedList import detected ('{joined}')."),
                "Use Vec<T> or VecDeque<T> instead of LinkedList.",
            );
        }
        if last == "LazyLock" {
            self.check_version_feature(
                "lazy_lock",
                span,
                "std::sync::LazyLock",
                "Bump MSRV to >= 1.80 or use once_cell::sync::Lazy.",
            );
        } else if last == "OnceLock" {
            self.check_version_feature(
                "once_lock",
                span,
                "std::sync::OnceLock",
                "Bump MSRV to >= 1.70 or use once_cell::sync::OnceCell.",
            );
        }
        if self.is_core_crate
            && self.test_depth == 0
            && !self.is_test_file
            && segs.len() >= 2
            && segs[0] == "std"
            && matches!(segs[1].as_str(), "fs" | "net" | "process")
        {
            self.emit(
                "OR007",
                LintSeverity::Error,
                span,
                format!("Ambient I/O import '{joined}' inside core crate."),
                "Move filesystem, networking, and subprocess access behind Ring 1 port traits.",
            );
        }
    }
}

#[derive(Default)]
struct CloneCounter {
    count: usize,
    third_span: Option<Span>,
}

impl<'ast> Visit<'ast> for CloneCounter {
    fn visit_item(&mut self, _node: &'ast syn::Item) {
        // Do not count `.clone()` inside nested fn/impl/mod definitions.
    }

    fn visit_expr_method_call(&mut self, node: &'ast ExprMethodCall) {
        if node.method == "clone" && node.args.is_empty() {
            self.count += 1;
            if self.count == 3 {
                self.third_span = Some(node.method.span());
            }
        }
        visit::visit_expr_method_call(self, node);
    }
}

fn is_cfg_test(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        if !attr.path().is_ident("cfg") {
            return false;
        }
        let mut is_test = false;
        let _ = attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("test") {
                is_test = true;
            } else if meta.path.is_ident("all") {
                let mut inner_test = false;
                let _ = meta.parse_nested_meta(|inner| {
                    if inner.path.is_ident("test") {
                        inner_test = true;
                    }
                    Ok(())
                });
                if inner_test {
                    is_test = true;
                }
            }
            Ok(())
        });
        is_test
    })
}

fn is_test_attr(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        attr.path()
            .segments
            .last()
            .is_some_and(|s| s.ident == "test")
    })
}

fn path_to_string(path: &SynPath) -> String {
    path.segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect::<Vec<_>>()
        .join("::")
}

fn expr_contains_let_in_and_chain(expr: &Expr) -> bool {
    match expr {
        Expr::Let(_) => true,
        Expr::Binary(bin) if matches!(bin.op, BinOp::And(_)) => {
            expr_contains_let_in_and_chain(&bin.left) || expr_contains_let_in_and_chain(&bin.right)
        }
        _ => false,
    }
}

fn detect_rc_refcell_or_arc_mutex(path: &SynPath) -> Option<&'static str> {
    let seg = path.segments.last()?;
    let ident = seg.ident.to_string();
    let PathArguments::AngleBracketed(args) = &seg.arguments else {
        return None;
    };
    if ident == "Rc" && generic_args_contain_type(args, "RefCell") {
        return Some("Rc<RefCell<_>>");
    }
    if ident == "Arc" && generic_args_contain_type(args, "Mutex") {
        return Some("Arc<Mutex<_>>");
    }
    None
}

fn generic_args_contain_type(args: &syn::AngleBracketedGenericArguments, needle: &str) -> bool {
    args.args.iter().any(|arg| {
        if let GenericArgument::Type(Type::Path(tp)) = arg {
            tp.path.segments.last().is_some_and(|s| s.ident == needle)
        } else {
            false
        }
    })
}

fn variant_has_large_array(fields: &Fields) -> bool {
    fields
        .iter()
        .any(|field| type_has_large_unboxed_array(&field.ty))
}

fn type_has_large_unboxed_array(ty: &Type) -> bool {
    match ty {
        Type::Array(TypeArray { len, .. }) => {
            if let Expr::Lit(expr_lit) = len
                && let Lit::Int(lit_int) = &expr_lit.lit
                && let Ok(n) = lit_int.base10_parse::<usize>()
            {
                return n >= 128;
            }
            false
        }
        Type::Tuple(tup) => tup.elems.iter().any(type_has_large_unboxed_array),
        _ => false,
    }
}

/// Estimates `(declared_padding_bytes, sorted_optimal_padding_bytes)` for structs composed of
/// standard primitive/stdlib types with known 64-bit size & alignment.
fn estimate_struct_padding_waste(fields: &Fields) -> Option<(usize, usize)> {
    if fields.len() < 3 {
        return None;
    }
    let mut layouts = Vec::with_capacity(fields.len());
    for field in fields {
        layouts.push(known_size_align(&field.ty)?);
    }
    let declared_pad = compute_padding(&layouts);
    let mut sorted = layouts;
    sorted.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.0.cmp(&a.0)));
    let optimal_pad = compute_padding(&sorted);
    Some((declared_pad, optimal_pad))
}

fn compute_padding(layouts: &[(usize, usize)]) -> usize {
    let mut offset = 0usize;
    let mut max_align = 1usize;
    let mut padding = 0usize;
    for &(size, align) in layouts {
        let a = align.max(1);
        max_align = max_align.max(a);
        let rem = offset % a;
        if rem != 0 {
            let pad = a - rem;
            padding += pad;
            offset += pad;
        }
        offset += size;
    }
    let tail_rem = offset % max_align;
    if tail_rem != 0 {
        padding += max_align - tail_rem;
    }
    padding
}

fn known_size_align(ty: &Type) -> Option<(usize, usize)> {
    match ty {
        Type::Path(tp) => {
            let seg = tp.path.segments.last()?;
            let name = seg.ident.to_string();
            match name.as_str() {
                "bool" | "u8" | "i8" => Some((1, 1)),
                "u16" | "i16" => Some((2, 2)),
                "u32" | "i32" | "f32" | "char" => Some((4, 4)),
                "u64" | "i64" | "f64" | "usize" | "isize" => Some((8, 8)),
                "u128" | "i128" => Some((16, 16)),
                "String" | "Vec" => Some((24, 8)),
                "Box" => Some((8, 8)),
                _ => None,
            }
        }
        Type::Array(TypeArray { elem, len, .. }) => {
            let (sz, al) = known_size_align(elem)?;
            if let Expr::Lit(el) = len
                && let Lit::Int(li) = &el.lit
                && let Ok(n) = li.base10_parse::<usize>()
            {
                return Some((sz.checked_mul(n)?, al));
            }
            None
        }
        _ => None,
    }
}
