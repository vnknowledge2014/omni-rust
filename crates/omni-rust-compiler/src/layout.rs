//! Exact memory layout inspection for Rust structs using a stable-compatible
//! `size_of` / `align_of` / `offset_of!` probe (plus optional nightly `-Z print-type-sizes`).

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use omni_rust_core::schema::{Edition, FieldLayoutV1, TypeLayoutReportV1};
use omni_rust_ports::{CommandSpec, OsProcessRunner, ProcessPort};
use omni_rust_up::resolver::{list_installed_toolchains, resolve_for_workspace, rustup_which};

use crate::CompilerError;

#[derive(Debug, Clone)]
struct ParsedField {
    name: String,
    type_name: String,
}

/// Inspects exact sizes, alignments, field offsets, and padding waste for every
/// type listed in `names` declared inside `type_defs_and_names`.
///
/// Uses nightly `-Z print-type-sizes` when a nightly toolchain is installed and
/// gracefully falls back to a stable-compatible `std::mem::{size_of, align_of, offset_of!}`
/// probe binary compiled with the `omni-rust-up`-resolved toolchain.
pub fn inspect_type_layouts(
    type_defs_and_names: &str,
    names: &[&str],
    edition: Edition,
) -> Result<Vec<TypeLayoutReportV1>, CompilerError> {
    if names.is_empty() {
        return Err(CompilerError::InvalidInput {
            reason: "names must contain at least one type name".to_owned(),
        });
    }
    for &name in names {
        if !is_valid_type_path(name) {
            return Err(CompilerError::InvalidInput {
                reason: format!("invalid Rust type name '{name}'"),
            });
        }
    }

    let tmp = tempfile::tempdir().map_err(|err| CompilerError::Io {
        path: "tempdir".to_owned(),
        message: err.to_string(),
    })?;
    let runner = OsProcessRunner::new();

    if let Some(nightly_reports) =
        try_nightly_print_type_sizes(&runner, tmp.path(), type_defs_and_names, names, edition)
    {
        return Ok(nightly_reports);
    }

    let resolved = resolve_for_workspace(tmp.path(), None)?;
    let probe_src = build_stable_probe_source(type_defs_and_names, names);
    let probe_rs = tmp.path().join("layout_probe.rs");
    let probe_bin = tmp.path().join("layout_probe_bin");

    fs::write(&probe_rs, probe_src).map_err(|err| CompilerError::Io {
        path: probe_rs.display().to_string(),
        message: err.to_string(),
    })?;

    let mut compile = CommandSpec::new(
        resolved.rustc_path.to_string_lossy().into_owned(),
        [
            "--edition".to_owned(),
            edition.as_str().to_owned(),
            "-o".to_owned(),
            probe_bin.display().to_string(),
            probe_rs.display().to_string(),
        ],
    );
    compile.env_set = resolved
        .env_overrides
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    compile.timeout_ms = 60_000;
    compile.max_output_bytes = 4 * 1024 * 1024;

    let compile_out = runner.run(&compile)?;
    if compile_out.timed_out || !compile_out.success() {
        return Err(CompilerError::CommandFailed {
            program: resolved.rustc_path.display().to_string(),
            status: compile_out.exit_code,
            stderr: compile_out.stderr_lossy(),
        });
    }

    let mut run = CommandSpec::new(
        probe_bin.to_string_lossy().into_owned(),
        std::iter::empty::<&str>(),
    );
    run.timeout_ms = 10_000;
    run.max_output_bytes = 4 * 1024 * 1024;
    let run_out = runner.run(&run)?;
    if run_out.timed_out || !run_out.success() {
        return Err(CompilerError::CommandFailed {
            program: probe_bin.display().to_string(),
            status: run_out.exit_code,
            stderr: run_out.stderr_lossy(),
        });
    }

    let reports: Vec<TypeLayoutReportV1> = serde_json::from_str(&run_out.stdout_lossy())?;
    Ok(reports)
}

fn try_nightly_print_type_sizes(
    runner: &OsProcessRunner,
    tmp_dir: &Path,
    type_defs: &str,
    names: &[&str],
    edition: Edition,
) -> Option<Vec<TypeLayoutReportV1>> {
    let toolchains = list_installed_toolchains(runner).ok()?;
    let nightly = toolchains.iter().find(|tc| tc.is_nightly)?;
    let rustc = rustup_which(runner, &nightly.name, "rustc")?;

    let mut src = String::from("#![allow(dead_code)]\n");
    src.push_str(type_defs);
    src.push_str("\npub fn __rb_keep() -> usize {\n    let mut s = 0usize;\n");
    for name in names {
        let _ = writeln!(src, "    s += std::mem::size_of::<{name}>();");
    }
    src.push_str("    s\n}\n");

    let rs_path = tmp_dir.join("nightly_sizes.rs");
    let out_path = tmp_dir.join("nightly_sizes.rlib");
    fs::write(&rs_path, src).ok()?;

    let mut spec = CommandSpec::new(
        rustc.to_string_lossy().into_owned(),
        [
            "--edition".to_owned(),
            edition.as_str().to_owned(),
            "--crate-type=lib".to_owned(),
            "-Z".to_owned(),
            "print-type-sizes".to_owned(),
            "-o".to_owned(),
            out_path.display().to_string(),
            rs_path.display().to_string(),
        ],
    );
    spec.timeout_ms = 60_000;
    spec.max_output_bytes = 8 * 1024 * 1024;
    let out = runner.run(&spec).ok()?;
    if !out.success() {
        return None;
    }

    let combined = format!("{}\n{}", out.stdout_lossy(), out.stderr_lossy());
    let parsed = parse_print_type_sizes_output(&combined, names);
    if parsed.len() == names.len() {
        Some(parsed)
    } else {
        None
    }
}

/// Parses `rustc -Z print-type-sizes` output for the requested type `names`.
#[must_use]
pub fn parse_print_type_sizes_output(output: &str, names: &[&str]) -> Vec<TypeLayoutReportV1> {
    let mut reports = Vec::new();
    let mut current: Option<TypeLayoutReportV1> = None;

    for raw_line in output.lines() {
        let Some(body) = raw_line.strip_prefix("print-type-size ") else {
            continue;
        };
        if let Some(after_type) = body.strip_prefix("type: `") {
            if let Some(prev) = current.take() {
                reports.push(prev);
            }
            let Some(end_tick) = after_type.find('`') else {
                continue;
            };
            let full_name = &after_type[..end_tick];
            let matched = names
                .iter()
                .copied()
                .find(|n| full_name == *n || full_name.ends_with(&format!("::{n}")));
            let Some(type_name) = matched else {
                continue;
            };
            let total_size_bytes = extract_number_before(after_type, " bytes").unwrap_or(0);
            let align_bytes = extract_number_after(after_type, "alignment: ").unwrap_or(0);
            current = Some(TypeLayoutReportV1 {
                type_name: type_name.to_owned(),
                total_size_bytes,
                align_bytes,
                padding_bytes: 0,
                fields: Vec::new(),
                method: "rustc_print_type_sizes".to_owned(),
            });
            continue;
        }

        if let Some(report) = current.as_mut() {
            let trimmed = body.trim();
            if let Some(after_field) = trimmed.strip_prefix("field `.")
                && let Some(end_tick) = after_field.find('`')
            {
                let name = after_field[..end_tick].to_owned();
                let size_bytes = extract_number_after(after_field, ": ").unwrap_or(0);
                let offset_bytes = extract_number_after(after_field, "offset: ").unwrap_or(0);
                let align_bytes = extract_number_after(after_field, "alignment: ").unwrap_or(0);
                report.fields.push(FieldLayoutV1 {
                    name,
                    type_name: "unknown".to_owned(),
                    offset_bytes,
                    size_bytes,
                    align_bytes,
                });
            } else if trimmed.starts_with("padding:") || trimmed.starts_with("end padding:") {
                let pad = extract_number_after(trimmed, "padding: ").unwrap_or(0);
                report.padding_bytes = report.padding_bytes.saturating_add(pad);
            }
        }
    }

    if let Some(last) = current.take() {
        reports.push(last);
    }

    reports
}

fn extract_number_after(text: &str, marker: &str) -> Option<usize> {
    let idx = text.find(marker)?;
    let tail = text.get(idx + marker.len()..)?.trim_start();
    let end = tail
        .bytes()
        .position(|b| !b.is_ascii_digit())
        .unwrap_or(tail.len());
    tail.get(..end)?.parse::<usize>().ok()
}

fn extract_number_before(text: &str, marker: &str) -> Option<usize> {
    let idx = text.find(marker)?;
    let prefix = text.get(..idx)?.trim_end();
    let start = prefix
        .bytes()
        .rposition(|b| !b.is_ascii_digit())
        .map_or(0, |p| p + 1);
    prefix.get(start..)?.parse::<usize>().ok()
}

fn build_stable_probe_source(type_defs: &str, names: &[&str]) -> String {
    let mut src = String::from("#![allow(dead_code, unused_imports)]\n");
    src.push_str(type_defs);
    src.push_str(
        r#"

fn __rb_json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

fn main() {
    let mut reports: Vec<String> = Vec::new();
"#,
    );

    for &name in names {
        let fields = parse_struct_fields(type_defs, name);
        let _ = writeln!(src, "    {{");
        let _ = writeln!(src, "        let total = std::mem::size_of::<{name}>();");
        let _ = writeln!(src, "        let align = std::mem::align_of::<{name}>();");
        let _ = writeln!(src, "        let mut field_json: Vec<String> = Vec::new();");
        let _ = writeln!(src, "        let mut field_size_sum: usize = 0;");
        for field in &fields {
            let fname = &field.name;
            let fty = &field.type_name;
            let _ = writeln!(
                src,
                "        let off = std::mem::offset_of!({name}, {fname});"
            );
            let _ = writeln!(src, "        let fsz = std::mem::size_of::<{fty}>();");
            let _ = writeln!(src, "        let fal = std::mem::align_of::<{fty}>();");
            let _ = writeln!(src, "        field_size_sum += fsz;");
            let _ = writeln!(
                src,
                "        field_json.push(format!(\"{{{{\\\"name\\\":\\\"{{}}\\\",\\\"type_name\\\":\\\"{{}}\\\",\\\"offset_bytes\\\":{{off}},\\\"size_bytes\\\":{{fsz}},\\\"align_bytes\\\":{{fal}}}}}}\", __rb_json_escape(\"{fname}\"), __rb_json_escape(\"{}\")));",
                escape_rust_str(fty)
            );
        }
        let has_fields = !fields.is_empty();
        if has_fields {
            let _ = writeln!(
                src,
                "        let padding = total.saturating_sub(field_size_sum);"
            );
        } else {
            let _ = writeln!(src, "        let padding = 0usize;");
        }
        let _ = writeln!(
            src,
            "        reports.push(format!(\"{{{{\\\"type_name\\\":\\\"{{}}\\\",\\\"total_size_bytes\\\":{{total}},\\\"align_bytes\\\":{{align}},\\\"padding_bytes\\\":{{padding}},\\\"fields\\\":[{{}}],\\\"method\\\":\\\"stable_offset_of_probe\\\"}}}}\", __rb_json_escape(\"{name}\"), field_json.join(\",\")));"
        );
        let _ = writeln!(src, "    }}");
    }

    src.push_str("    println!(\"[{}]\", reports.join(\",\"));\n}\n");
    src
}

fn escape_rust_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            c => out.push(c),
        }
    }
    out
}

fn parse_struct_fields(source: &str, target_name: &str) -> Vec<ParsedField> {
    let clean = strip_comments(source);
    let simple_name = target_name.rsplit("::").next().unwrap_or(target_name);
    let needle = format!("struct {simple_name}");
    let mut search_from = 0usize;

    while let Some(rel) = clean.get(search_from..).and_then(|s| s.find(&needle)) {
        let pos = search_from + rel;
        let after = pos + needle.len();
        search_from = after;

        let left_ok = pos == 0
            || clean
                .as_bytes()
                .get(pos - 1)
                .is_none_or(|b| !(b.is_ascii_alphanumeric() || *b == b'_'));
        let tail = clean.get(after..).unwrap_or("");
        let right_ok = tail
            .as_bytes()
            .first()
            .is_some_and(|b| b.is_ascii_whitespace() || *b == b'{');
        if !left_ok || !right_ok {
            continue;
        }

        let trimmed_tail = tail.trim_start();
        if !trimmed_tail.starts_with('{') {
            return Vec::new();
        }
        let Some(body) = extract_brace_body(trimmed_tail) else {
            return Vec::new();
        };
        return parse_field_list(body);
    }

    Vec::new()
}

fn extract_brace_body(starts_with_open: &str) -> Option<&str> {
    let mut depth = 0usize;
    let mut start = None;
    for (idx, ch) in starts_with_open.char_indices() {
        match ch {
            '{' => {
                if depth == 0 {
                    start = Some(idx + 1);
                }
                depth += 1;
            }
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    let s = start?;
                    return starts_with_open.get(s..idx);
                }
            }
            _ => {}
        }
    }
    None
}

fn parse_field_list(body: &str) -> Vec<ParsedField> {
    let mut fields = Vec::new();
    for entry in split_top_level_commas(body) {
        let mut trimmed = strip_leading_attrs(entry).trim();
        if trimmed.is_empty() {
            continue;
        }
        trimmed = strip_visibility(trimmed).trim();
        let Some((raw_name, raw_type)) = trimmed.split_once(':') else {
            continue;
        };
        let name = raw_name.trim();
        let type_name = raw_type.trim();
        if !name.is_empty()
            && !type_name.is_empty()
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            fields.push(ParsedField {
                name: name.to_owned(),
                type_name: type_name.to_owned(),
            });
        }
    }
    fields
}

fn split_top_level_commas(body: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut angle = 0usize;
    let mut paren = 0usize;
    let mut bracket = 0usize;
    let mut brace = 0usize;
    let mut start = 0usize;

    for (idx, ch) in body.char_indices() {
        match ch {
            '<' => angle += 1,
            '>' => angle = angle.saturating_sub(1),
            '(' => paren += 1,
            ')' => paren = paren.saturating_sub(1),
            '[' => bracket += 1,
            ']' => bracket = bracket.saturating_sub(1),
            '{' => brace += 1,
            '}' => brace = brace.saturating_sub(1),
            ',' if angle == 0 && paren == 0 && bracket == 0 && brace == 0 => {
                if let Some(slice) = body.get(start..idx) {
                    parts.push(slice);
                }
                start = idx + 1;
            }
            _ => {}
        }
    }
    if let Some(tail) = body.get(start..) {
        parts.push(tail);
    }
    parts
}

fn strip_leading_attrs(mut s: &str) -> &str {
    loop {
        let t = s.trim_start();
        if let Some(after_hash) = t.strip_prefix("#[") {
            let mut depth = 1usize;
            let mut end_idx = None;
            for (idx, ch) in after_hash.char_indices() {
                match ch {
                    '[' => depth += 1,
                    ']' => {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            end_idx = Some(idx + 1);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            if let Some(end) = end_idx
                && let Some(rest) = after_hash.get(end..)
            {
                s = rest;
                continue;
            }
        }
        return t;
    }
}

fn strip_visibility(s: &str) -> &str {
    if let Some(rest) = s.strip_prefix("pub(")
        && let Some(close) = rest.find(')')
        && let Some(after) = rest.get(close + 1..)
    {
        return after;
    }
    if let Some(rest) = s.strip_prefix("pub ") {
        return rest;
    }
    s
}

fn strip_comments(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut in_block = false;
    for line in source.lines() {
        let bytes = line.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            let b = bytes[i];
            if in_block {
                if b == b'*' && bytes.get(i + 1) == Some(&b'/') {
                    in_block = false;
                    i += 2;
                } else {
                    i += 1;
                }
                continue;
            }
            if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
                break;
            }
            if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
                in_block = true;
                i += 2;
                continue;
            }
            out.push(b as char);
            i += 1;
        }
        out.push('\n');
    }
    out
}

fn is_valid_type_path(name: &str) -> bool {
    !name.is_empty()
        && name.split("::").all(|seg| {
            !seg.is_empty()
                && seg
                    .as_bytes()
                    .first()
                    .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
                && seg.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_struct_fields_with_attrs_and_visibility() {
        let src = r#"
#[repr(C)]
pub struct Padded {
    // first byte
    pub a: u8,
    pub(crate) b: u64,
    #[allow(dead_code)]
    c: Option<(u8, u16)>,
}
"#;
        let fields = parse_struct_fields(src, "Padded");
        assert_eq!(fields.len(), 3);
        assert_eq!(fields[0].name, "a");
        assert_eq!(fields[0].type_name, "u8");
        assert_eq!(fields[1].name, "b");
        assert_eq!(fields[1].type_name, "u64");
        assert_eq!(fields[2].name, "c");
        assert_eq!(fields[2].type_name, "Option<(u8, u16)>");
    }

    #[test]
    fn parses_nightly_print_type_sizes_sample() {
        let sample = r#"
print-type-size type: `demo::Padded`: 24 bytes, alignment: 8 bytes
print-type-size     field `.b`: 8 bytes, offset: 0 bytes, alignment: 8 bytes
print-type-size     field `.a`: 1 bytes, offset: 8 bytes, alignment: 1 bytes
print-type-size     padding: 7 bytes
print-type-size     end padding: 7 bytes
"#;
        let reports = parse_print_type_sizes_output(sample, &["Padded"]);
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].type_name, "Padded");
        assert_eq!(reports[0].total_size_bytes, 24);
        assert_eq!(reports[0].align_bytes, 8);
        assert_eq!(reports[0].padding_bytes, 14);
        assert_eq!(reports[0].fields.len(), 2);
        assert_eq!(reports[0].method, "rustc_print_type_sizes");
    }
}
