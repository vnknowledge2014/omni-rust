//! Parsers for textual `rustc --emit=mir` dumps and `rustc_public` JSON MIR summaries.

use omni_rust_core::schema::MirFunctionSummaryV1;
use serde_json::Value;

use crate::BorrowError;

const ALLOC_MARKERS: &[&str] = &[
    "exchange_malloc",
    "__rust_alloc",
    "alloc::alloc",
    "alloc_zeroed",
];

/// Parses textual MIR produced by `rustc --emit=mir` into per-function summaries.
///
/// Captures basic blocks (`bbN:`), branch terminators (`switchInt` / `goto`),
/// `StorageLive` / `StorageDead` markers, `drop(...)` edges, call targets,
/// allocation call sites (`exchange_malloc`, `__rust_alloc`, `alloc::alloc`),
/// and `unsafe` indicators.
#[must_use]
pub fn parse_textual_mir(mir_text: &str) -> Vec<MirFunctionSummaryV1> {
    let mut summaries = Vec::new();
    let mut current: Option<MirFunctionSummaryV1> = None;
    let mut brace_depth: usize = 0;

    for raw_line in mir_text.lines() {
        let line = strip_line_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }

        if current.is_none() {
            if let Some(header) = parse_mir_fn_header(line) {
                let opens = line.bytes().filter(|&b| b == b'{').count();
                let closes = line.bytes().filter(|&b| b == b'}').count();
                let summary = MirFunctionSummaryV1 {
                    name: header.name,
                    basic_blocks: 0,
                    branches: 0,
                    storage_live_count: 0,
                    storage_dead_count: 0,
                    drop_edges: 0,
                    calls: Vec::new(),
                    alloc_sites: Vec::new(),
                    has_unsafe: header.is_unsafe,
                };
                if opens > closes {
                    brace_depth = opens - closes;
                    current = Some(summary);
                } else {
                    summaries.push(summary);
                }
            }
            continue;
        }

        if let Some(summary) = current.as_mut() {
            analyze_mir_line(line, summary);
            let opens = line.bytes().filter(|&b| b == b'{').count();
            let closes = line.bytes().filter(|&b| b == b'}').count();
            brace_depth = brace_depth.saturating_add(opens).saturating_sub(closes);
            if brace_depth == 0
                && let Some(finished) = current.take()
            {
                summaries.push(finished);
            }
        }
    }

    if let Some(unfinished) = current.take() {
        summaries.push(unfinished);
    }

    summaries
}

struct MirHeader {
    name: String,
    is_unsafe: bool,
}

fn parse_mir_fn_header(line: &str) -> Option<MirHeader> {
    if !line.contains('{') {
        return None;
    }
    let fn_pos = find_keyword(line, "fn ")?;
    let prefix = line.get(..fn_pos).unwrap_or("");
    let is_unsafe = contains_word(prefix, "unsafe");
    let after_fn = line.get(fn_pos + 3..)?.trim_start();
    let name_end = after_fn.find('(')?;
    let name = after_fn.get(..name_end)?.trim();
    if name.is_empty() {
        return None;
    }
    Some(MirHeader {
        name: name.to_owned(),
        is_unsafe,
    })
}

fn analyze_mir_line(line: &str, summary: &mut MirFunctionSummaryV1) {
    if is_basic_block_label(line) {
        summary.basic_blocks = summary.basic_blocks.saturating_add(1);
    }

    summary.branches = summary
        .branches
        .saturating_add(line.matches("switchInt(").count())
        .saturating_add(line.matches("goto ->").count());

    summary.storage_live_count = summary
        .storage_live_count
        .saturating_add(line.matches("StorageLive(").count());
    summary.storage_dead_count = summary
        .storage_dead_count
        .saturating_add(line.matches("StorageDead(").count());

    if line.starts_with("drop(") || line.contains(" drop(") {
        summary.drop_edges = summary.drop_edges.saturating_add(1);
    }

    if contains_word(line, "unsafe")
        || line.contains("std::mem::transmute")
        || line.contains("core::mem::transmute")
    {
        summary.has_unsafe = true;
    }

    if let Some(callee) = extract_mir_callee(line) {
        if is_alloc_symbol(&callee) {
            summary.alloc_sites.push(callee.clone());
        }
        summary.calls.push(callee);
    } else if is_alloc_symbol(line) {
        for &marker in ALLOC_MARKERS {
            if line.contains(marker) {
                summary.alloc_sites.push(marker.to_owned());
                break;
            }
        }
    }
}

fn is_basic_block_label(line: &str) -> bool {
    let Some(rest) = line.strip_prefix("bb") else {
        return false;
    };
    let digits_end = rest
        .bytes()
        .position(|b| !b.is_ascii_digit())
        .unwrap_or(rest.len());
    if digits_end == 0 {
        return false;
    }
    let tail = rest.get(digits_end..).unwrap_or("");
    tail.starts_with(':') || tail.starts_with(" (")
}

fn extract_mir_callee(line: &str) -> Option<String> {
    // MIR call terminators look like:
    //   _3 = foo::bar(move _1) -> [return: bb1, unwind: bb2];
    //   _4 = <Vec<u8> as Foo>::baz(move _1) -> bb1;
    //   foo(const 1_i32) -> bb2;
    let arrow_pos = line.find(" -> ")?;
    let lhs_and_call = line.get(..arrow_pos)?.trim();
    if lhs_and_call.starts_with("goto")
        || lhs_and_call.starts_with("drop(")
        || lhs_and_call.starts_with("switchInt(")
        || lhs_and_call.starts_with("assert(")
        || lhs_and_call.starts_with("falseEdge")
        || lhs_and_call.starts_with("falseUnwind")
    {
        return None;
    }

    let call_expr = match lhs_and_call.find(" = ") {
        Some(eq_pos) => lhs_and_call.get(eq_pos + 3..)?.trim(),
        None => lhs_and_call,
    };

    let open_paren = call_expr.find('(')?;
    let callee = call_expr.get(..open_paren)?.trim();
    if callee.is_empty()
        || matches!(
            callee,
            "copy" | "move" | "const" | "StorageLive" | "StorageDead"
        )
    {
        return None;
    }
    // Exclude tuple or struct assignments that have no function path.
    if callee.starts_with('(') || callee.contains(' ') && !callee.contains("::") {
        return None;
    }
    Some(callee.to_owned())
}

fn is_alloc_symbol(text: &str) -> bool {
    ALLOC_MARKERS.iter().any(|marker| text.contains(marker))
}

fn strip_line_comment(line: &str) -> &str {
    line.split("//").next().unwrap_or(line)
}

fn find_keyword(haystack: &str, kw: &str) -> Option<usize> {
    let mut start = 0usize;
    while let Some(rel) = haystack.get(start..).and_then(|s| s.find(kw)) {
        let pos = start + rel;
        let left_ok = pos == 0
            || haystack
                .as_bytes()
                .get(pos - 1)
                .is_none_or(|b| !b.is_ascii_alphanumeric() && *b != b'_');
        if left_ok {
            return Some(pos);
        }
        start = pos + kw.len();
    }
    None
}

fn contains_word(haystack: &str, word: &str) -> bool {
    let mut start = 0usize;
    while let Some(rel) = haystack.get(start..).and_then(|s| s.find(word)) {
        let pos = start + rel;
        let end = pos + word.len();
        let left_ok = pos == 0
            || haystack
                .as_bytes()
                .get(pos - 1)
                .is_none_or(|b| !b.is_ascii_alphanumeric() && *b != b'_');
        let right_ok = haystack
            .as_bytes()
            .get(end)
            .is_none_or(|b| !b.is_ascii_alphanumeric() && *b != b'_');
        if left_ok && right_ok {
            return true;
        }
        start = end;
    }
    false
}

/// Parses structured `rustc_public` / stable-MIR JSON into [`MirFunctionSummaryV1`] items.
///
/// Accepts either:
/// - a JSON array of function objects,
/// - a JSON object wrapping `"functions"`, `"items"`, or `"bodies"`, or
/// - a single function object.
///
/// Each function object may use either the flat [`MirFunctionSummaryV1`] field
/// layout or a structured basic-block representation (`blocks` / `basic_blocks`
/// arrays with `statements` and `terminator`).
pub fn parse_rustc_public_json(json_str: &str) -> Result<Vec<MirFunctionSummaryV1>, BorrowError> {
    let root: Value = serde_json::from_str(json_str)
        .map_err(|err| BorrowError::InvalidMirJson(err.to_string()))?;

    let items: Vec<&Value> = match &root {
        Value::Array(arr) => arr.iter().collect(),
        Value::Object(map) => {
            if let Some(Value::Array(arr)) = map
                .get("functions")
                .or_else(|| map.get("items"))
                .or_else(|| map.get("bodies"))
            {
                arr.iter().collect()
            } else if map.contains_key("name") || map.contains_key("symbol") {
                vec![&root]
            } else {
                return Err(BorrowError::InvalidMirJson(
                    "expected object with 'functions', 'items', 'bodies', or 'name'".to_owned(),
                ));
            }
        }
        _ => {
            return Err(BorrowError::InvalidMirJson(
                "root JSON value must be an array or object".to_owned(),
            ));
        }
    };

    let mut out = Vec::with_capacity(items.len());
    for (idx, item) in items.iter().enumerate() {
        out.push(parse_json_function(item, idx)?);
    }
    Ok(out)
}

fn parse_json_function(val: &Value, idx: usize) -> Result<MirFunctionSummaryV1, BorrowError> {
    let obj = val.as_object().ok_or_else(|| {
        BorrowError::InvalidMirJson(format!("function entry {idx} is not a JSON object"))
    })?;

    // Fast path when entry already matches `MirFunctionSummaryV1` directly.
    if obj.get("basic_blocks").is_some_and(Value::is_number) {
        return serde_json::from_value::<MirFunctionSummaryV1>(val.clone())
            .map_err(|err| BorrowError::InvalidMirJson(format!("entry {idx}: {err}")));
    }

    let name = obj
        .get("name")
        .or_else(|| obj.get("symbol"))
        .and_then(Value::as_str)
        .ok_or_else(|| BorrowError::InvalidMirJson(format!("entry {idx} missing 'name'")))?
        .to_owned();

    let blocks = obj
        .get("blocks")
        .or_else(|| obj.get("basic_blocks"))
        .and_then(Value::as_array)
        .ok_or_else(|| {
            BorrowError::InvalidMirJson(format!(
                "entry {idx} ('{name}') missing numeric 'basic_blocks' or 'blocks' array"
            ))
        })?;

    let mut branches = 0usize;
    let mut storage_live_count = 0usize;
    let mut storage_dead_count = 0usize;
    let mut drop_edges = 0usize;
    let mut calls = Vec::new();
    let mut alloc_sites = Vec::new();
    let mut has_unsafe = obj
        .get("has_unsafe")
        .and_then(Value::as_bool)
        .unwrap_or(false)
        || obj
            .get("unsafety")
            .and_then(Value::as_str)
            .is_some_and(|u| u.eq_ignore_ascii_case("unsafe"));

    for block in blocks {
        if let Some(stmts) = block.get("statements").and_then(Value::as_array) {
            for stmt in stmts {
                let text = stmt_kind_label(stmt);
                if text.contains("StorageLive") {
                    storage_live_count = storage_live_count.saturating_add(1);
                } else if text.contains("StorageDead") {
                    storage_dead_count = storage_dead_count.saturating_add(1);
                }
                if text.contains("unsafe") || text.contains("Unsafe") {
                    has_unsafe = true;
                }
            }
        }

        if let Some(term) = block.get("terminator") {
            let kind = term
                .get("kind")
                .and_then(Value::as_str)
                .or_else(|| term.as_str())
                .unwrap_or("");
            match kind {
                "SwitchInt" | "switchInt" | "Goto" | "goto" => {
                    branches = branches.saturating_add(1);
                }
                "Drop" | "drop" => {
                    drop_edges = drop_edges.saturating_add(1);
                }
                "Call" | "call" => {
                    if let Some(func) = term
                        .get("func")
                        .or_else(|| term.get("callee"))
                        .and_then(Value::as_str)
                    {
                        if is_alloc_symbol(func) {
                            alloc_sites.push(func.to_owned());
                        }
                        calls.push(func.to_owned());
                    }
                }
                other => {
                    if other.contains("SwitchInt") || other.contains("Goto") {
                        branches = branches.saturating_add(1);
                    } else if other.contains("Drop") {
                        drop_edges = drop_edges.saturating_add(1);
                    }
                }
            }
            if term.get("unsafe").and_then(Value::as_bool).unwrap_or(false) {
                has_unsafe = true;
            }
        }
    }

    Ok(MirFunctionSummaryV1 {
        name,
        basic_blocks: blocks.len(),
        branches,
        storage_live_count,
        storage_dead_count,
        drop_edges,
        calls,
        alloc_sites,
        has_unsafe,
    })
}

fn stmt_kind_label(stmt: &Value) -> &str {
    match stmt {
        Value::String(s) => s.as_str(),
        Value::Object(map) => map.get("kind").and_then(Value::as_str).unwrap_or(""),
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn parses_textual_mir_counts_and_alloc_markers() {
        let mir = r#"
fn allocate_vec(_1: usize) -> Vec<u8> {
    let mut _2: *mut u8;
    bb0: {
        StorageLive(_2);
        _2 = alloc::alloc::exchange_malloc(const 16_usize, const 1_usize) -> [return: bb1, unwind continue];
    }
    bb1: {
        switchInt(_1) -> [0: bb2, otherwise: bb3];
    }
    bb2: {
        drop(_2) -> [return: bb4, unwind: bb5];
    }
    bb3: {
        _3 = __rust_alloc(const 8_usize, const 8_usize) -> bb4;
    }
    bb4: {
        StorageDead(_2);
        goto -> bb6;
    }
    bb5 (cleanup): {
        resume;
    }
    bb6: {
        return;
    }
}

unsafe fn raw_read(_1: *const u8) -> u8 {
    bb0: {
        return;
    }
}
"#;
        let summaries = parse_textual_mir(mir);
        assert_eq!(summaries.len(), 2);

        let f = &summaries[0];
        assert_eq!(f.name, "allocate_vec");
        assert_eq!(f.basic_blocks, 7);
        assert_eq!(f.branches, 2); // switchInt + goto
        assert_eq!(f.storage_live_count, 1);
        assert_eq!(f.storage_dead_count, 1);
        assert_eq!(f.drop_edges, 1);
        assert_eq!(f.calls.len(), 2);
        assert_eq!(f.alloc_sites.len(), 2);
        assert!(!f.has_unsafe);

        let g = &summaries[1];
        assert_eq!(g.name, "raw_read");
        assert_eq!(g.basic_blocks, 1);
        assert!(g.has_unsafe);
    }

    #[test]
    fn parses_rustc_public_structured_and_flat_json() {
        let structured = r#"{
            "functions": [
                {
                    "name": "demo::work",
                    "unsafety": "Unsafe",
                    "blocks": [
                        {
                            "statements": [{"kind": "StorageLive"}, "Assign"],
                            "terminator": {"kind": "Call", "func": "alloc::alloc::alloc"}
                        },
                        {
                            "statements": [],
                            "terminator": {"kind": "SwitchInt"}
                        },
                        {
                            "statements": [{"kind": "StorageDead"}],
                            "terminator": {"kind": "Drop"}
                        }
                    ]
                }
            ]
        }"#;
        let res = parse_rustc_public_json(structured).unwrap();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].name, "demo::work");
        assert_eq!(res[0].basic_blocks, 3);
        assert_eq!(res[0].branches, 1);
        assert_eq!(res[0].storage_live_count, 1);
        assert_eq!(res[0].storage_dead_count, 1);
        assert_eq!(res[0].drop_edges, 1);
        assert_eq!(res[0].alloc_sites, vec!["alloc::alloc::alloc".to_owned()]);
        assert!(res[0].has_unsafe);

        let flat = serde_json::to_string(&res).unwrap();
        let roundtrip = parse_rustc_public_json(&flat).unwrap();
        assert_eq!(roundtrip, res);
    }

    #[test]
    fn rejects_invalid_mir_json() {
        assert!(parse_rustc_public_json("{not valid json").is_err());
        assert!(parse_rustc_public_json("42").is_err());
        assert!(parse_rustc_public_json(r#"{"foo": 1}"#).is_err());
    }

    proptest! {
        #[test]
        fn mir_parsers_never_panic_on_arbitrary_text(raw in ".*") {
            let _ = parse_textual_mir(&raw);
            let _ = parse_rustc_public_json(&raw);
        }
    }
}
