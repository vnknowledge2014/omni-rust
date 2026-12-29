//! Parsing `rustc --error-format=json` diagnostics and extracting structured
//! [`BorrowLoanGraphV1`] representations for common borrow-checker error codes.

use omni_rust_core::schema::{
    BorrowLoanGraphV1, CompilerDiagnosticV1, DiagnosticSpanV1, LoanEntryV1, LoanKind,
};
use serde_json::Value;

/// Borrow-checker and lifetime error codes supported by loan-graph extraction.
pub const SUPPORTED_BORROW_CODES: &[&str] = &[
    "E0382", "E0499", "E0502", "E0505", "E0506", "E0507", "E0515", "E0597", "E0106", "E0621",
];

/// Returns `true` if `code` is one of the supported borrow/lifetime error codes.
#[must_use]
pub fn is_supported_borrow_code(code: &str) -> bool {
    SUPPORTED_BORROW_CODES.contains(&code)
}

/// Parses line-delimited JSON output emitted by `rustc --error-format=json`
/// or `cargo check --message-format=json` into normalized [`CompilerDiagnosticV1`]s.
///
/// Non-JSON lines (such as progress headers) and unrelated Cargo messages (such
/// as `compiler-artifact` or `build-finished`) are ignored.
#[must_use]
pub fn parse_rustc_json_diagnostics(output: &str) -> Vec<CompilerDiagnosticV1> {
    let mut diagnostics = Vec::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('{') {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };

        // Unwrap Cargo's `{ "reason": "compiler-message", "message": { ... } }` envelope.
        let diag_value = if value.get("reason").and_then(Value::as_str) == Some("compiler-message")
        {
            match value.get("message") {
                Some(inner) if inner.is_object() => inner,
                _ => continue,
            }
        } else if value.get("reason").is_some() {
            continue;
        } else {
            &value
        };

        if let Some(diag) = parse_single_diagnostic(diag_value) {
            diagnostics.push(diag);
        }
    }
    diagnostics
}

fn parse_single_diagnostic(val: &Value) -> Option<CompilerDiagnosticV1> {
    let level = val.get("level").and_then(Value::as_str)?.to_owned();
    let message = val.get("message").and_then(Value::as_str)?.to_owned();

    let code = match val.get("code") {
        Some(Value::Object(obj)) => obj.get("code").and_then(Value::as_str).map(str::to_owned),
        Some(Value::String(s)) => Some(s.clone()),
        _ => None,
    };

    let rendered = val
        .get("rendered")
        .and_then(Value::as_str)
        .map(str::to_owned);

    let spans = val
        .get("spans")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(parse_span).collect())
        .unwrap_or_default();

    Some(CompilerDiagnosticV1 {
        code,
        level,
        message,
        spans,
        rendered,
    })
}

fn parse_span(val: &Value) -> Option<DiagnosticSpanV1> {
    let file = val
        .get("file_name")
        .or_else(|| val.get("file"))
        .and_then(Value::as_str)?
        .to_owned();
    let line_start = val.get("line_start").and_then(Value::as_u64).unwrap_or(0) as usize;
    let line_end = val
        .get("line_end")
        .and_then(Value::as_u64)
        .unwrap_or(line_start as u64) as usize;
    let col_start = val
        .get("column_start")
        .or_else(|| val.get("col_start"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let col_end = val
        .get("column_end")
        .or_else(|| val.get("col_end"))
        .and_then(Value::as_u64)
        .unwrap_or(col_start as u64) as usize;
    let label = val.get("label").and_then(Value::as_str).map(str::to_owned);
    let is_primary = val
        .get("is_primary")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let text = match val.get("text") {
        Some(Value::Array(lines)) => {
            let joined: Vec<&str> = lines
                .iter()
                .filter_map(|item| item.get("text").and_then(Value::as_str))
                .collect();
            if joined.is_empty() {
                None
            } else {
                Some(joined.join("\n"))
            }
        }
        Some(Value::String(s)) => Some(s.clone()),
        _ => None,
    };

    Some(DiagnosticSpanV1 {
        file,
        line_start,
        line_end,
        col_start,
        col_end,
        label,
        is_primary,
        text,
    })
}

/// Extracts structured [`BorrowLoanGraphV1`] records from diagnostics whose
/// error codes belong to [`SUPPORTED_BORROW_CODES`].
#[must_use]
pub fn extract_borrow_loan_graphs(diags: &[CompilerDiagnosticV1]) -> Vec<BorrowLoanGraphV1> {
    let mut graphs = Vec::new();
    for diag in diags {
        let Some(code) = diag.code.as_deref() else {
            continue;
        };
        if !is_supported_borrow_code(code) {
            continue;
        }
        graphs.push(build_loan_graph(code, diag));
    }
    graphs
}

fn build_loan_graph(code: &str, diag: &CompilerDiagnosticV1) -> BorrowLoanGraphV1 {
    let primary_binding = extract_primary_binding(diag);
    let conflict_span = diag
        .spans
        .iter()
        .find(|s| s.is_primary)
        .or_else(|| diag.spans.first())
        .cloned();

    let drop_span = diag
        .spans
        .iter()
        .find(|s| {
            s.label.as_deref().is_some_and(|lbl| {
                let lower = lbl.to_ascii_lowercase();
                lower.contains("dropped here")
                    || lower.contains("while still borrowed")
                    || lower.contains("might be dropped")
            })
        })
        .cloned();

    let default_binding = primary_binding
        .clone()
        .unwrap_or_else(|| "<unknown>".to_owned());

    let mut loans = Vec::new();
    for span in &diag.spans {
        let label = span.label.as_deref().unwrap_or("");
        let kind = classify_loan_kind(code, label);
        let binding =
            extract_first_backticked_binding(label).unwrap_or_else(|| default_binding.clone());
        let note = if label.is_empty() {
            diag.message.clone()
        } else {
            label.to_owned()
        };
        loans.push(LoanEntryV1 {
            binding,
            kind,
            span: Some(span.clone()),
            note,
        });
    }

    if loans.is_empty() {
        loans.push(LoanEntryV1 {
            binding: default_binding,
            kind: classify_loan_kind(code, &diag.message),
            span: None,
            note: diag.message.clone(),
        });
    }

    let summary = match primary_binding.as_deref() {
        Some(binding) => format!(
            "{code} on `{binding}`: {} ({} loan event(s))",
            diag.message,
            loans.len()
        ),
        None => format!("{code}: {} ({} loan event(s))", diag.message, loans.len()),
    };

    BorrowLoanGraphV1 {
        error_code: code.to_owned(),
        primary_binding,
        message: diag.message.clone(),
        loans,
        conflict_span,
        drop_span,
        summary,
    }
}

fn classify_loan_kind(code: &str, text: &str) -> LoanKind {
    let lower = text.to_ascii_lowercase();
    if lower.contains("dropped here") || lower.contains("dropped while") {
        return LoanKind::DropConflict;
    }
    // Check "immutable" before "mutable" because "immutable" contains "mutable".
    if lower.contains("immutable borrow")
        || lower.contains("shared borrow")
        || lower.contains("borrowed as immutable")
    {
        return LoanKind::SharedBorrow;
    }
    if lower.contains("mutable borrow") || lower.contains("borrowed as mutable") {
        return LoanKind::MutBorrow;
    }
    if lower.contains("move occurs")
        || lower.contains("value moved")
        || lower.contains("moved here")
        || lower.contains("moved out")
        || lower.contains("after move")
        || lower.contains("cannot move out")
    {
        return LoanKind::Move;
    }
    if lower.contains("does not live long enough")
        || lower.contains("returns a value referencing")
        || lower.contains("returns a reference")
        || lower.contains("lifetime")
        || lower.contains("data flows into")
        || lower.contains("borrowed value")
    {
        return LoanKind::LifetimeEscape;
    }

    match code {
        "E0382" | "E0505" | "E0507" => LoanKind::Move,
        "E0499" | "E0506" => LoanKind::MutBorrow,
        "E0502" => LoanKind::SharedBorrow,
        "E0515" | "E0597" | "E0106" | "E0621" => LoanKind::LifetimeEscape,
        _ => LoanKind::SharedBorrow,
    }
}

fn extract_primary_binding(diag: &CompilerDiagnosticV1) -> Option<String> {
    // Prefer a concrete binding name inside backticks in the headline message.
    if let Some(binding) = extract_first_backticked_binding(&diag.message) {
        return Some(binding);
    }
    // Next check primary spans, then any remaining spans.
    for span in diag
        .spans
        .iter()
        .filter(|s| s.is_primary)
        .chain(diag.spans.iter().filter(|s| !s.is_primary))
    {
        if let Some(label) = span.label.as_deref()
            && let Some(binding) = extract_first_backticked_binding(label)
        {
            return Some(binding);
        }
    }
    None
}

fn extract_first_backticked_binding(text: &str) -> Option<String> {
    let mut rest = text;
    while let Some(open) = rest.find('`') {
        let after_open = rest.get(open + 1..)?;
        let close = after_open.find('`')?;
        let candidate = after_open.get(..close)?.trim();
        rest = after_open.get(close + 1..)?;

        if let Some(cleaned) = normalize_binding_token(candidate) {
            return Some(cleaned);
        }
    }
    None
}

fn normalize_binding_token(raw: &str) -> Option<String> {
    let mut s = raw.trim();
    while let Some(stripped) = s
        .strip_prefix("&mut ")
        .or_else(|| s.strip_prefix('&'))
        .or_else(|| s.strip_prefix('*'))
    {
        s = stripped.trim();
    }
    if s.is_empty() || s.starts_with('\'') {
        return None;
    }
    // Accept identifiers and dotted field accesses (`self.buf`, `state.items`).
    let valid_chars = s
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.');
    let first_ok = s
        .as_bytes()
        .first()
        .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_');
    if !valid_chars || !first_ok {
        return None;
    }
    // Exclude Rust error codes (e.g., `E0382`, `E0502`).
    if s.len() == 5
        && s.as_bytes().first() == Some(&b'E')
        && s.as_bytes()[1..].iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    // Exclude Rust keywords/types that often appear alone in backticks in messages.
    if matches!(
        s,
        "Copy"
            | "Clone"
            | "Send"
            | "Sync"
            | "Drop"
            | "Sized"
            | "String"
            | "Vec"
            | "Option"
            | "Result"
            | "Box"
            | "mut"
            | "ref"
            | "move"
            | "static"
    ) {
        return None;
    }
    Some(s.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn parses_rustc_and_cargo_json_and_skips_noise() {
        let sample = r#"
Compiling demo v0.1.0 (/tmp/demo)
{"reason":"compiler-artifact","package_id":"demo 0.1.0"}
{"reason":"compiler-message","message":{"code":{"code":"E0502","explanation":null},"level":"error","message":"cannot borrow `data` as mutable because it is also borrowed as immutable","spans":[{"file_name":"src/main.rs","line_start":3,"line_end":3,"column_start":13,"column_end":18,"is_primary":false,"label":"immutable borrow occurs here","text":[{"text":"    let r = &data;"}]},{"file_name":"src/main.rs","line_start":4,"line_end":4,"column_start":5,"column_end":17,"is_primary":true,"label":"mutable borrow occurs here","text":[{"text":"    data.push(1);"}]},{"file_name":"src/main.rs","line_start":5,"line_end":5,"column_start":19,"column_end":20,"is_primary":false,"label":"immutable borrow later used here","text":[{"text":"    println!(\"{r}\");"}]}],"rendered":"error[E0502]..."}}
{"code":{"code":"E0382"},"level":"error","message":"use of moved value: `items`","spans":[{"file_name":"src/lib.rs","line_start":8,"line_end":8,"column_start":5,"column_end":10,"is_primary":true,"label":"value used here after move","text":[{"text":"    items.len()"}]}]}
{"reason":"build-finished","success":false}
not json at all
"#;
        let diags = parse_rustc_json_diagnostics(sample);
        assert_eq!(diags.len(), 2);
        let graphs = extract_borrow_loan_graphs(&diags);
        assert_eq!(graphs.len(), 2);

        assert_eq!(graphs[0].error_code, "E0502");
        assert_eq!(graphs[0].primary_binding.as_deref(), Some("data"));
        assert_eq!(graphs[0].loans.len(), 3);
        assert_eq!(graphs[0].loans[0].kind, LoanKind::SharedBorrow);
        assert_eq!(graphs[0].loans[1].kind, LoanKind::MutBorrow);
        assert_eq!(
            graphs[0].conflict_span.as_ref().map(|s| s.line_start),
            Some(4)
        );

        assert_eq!(graphs[1].error_code, "E0382");
        assert_eq!(graphs[1].primary_binding.as_deref(), Some("items"));
        assert_eq!(graphs[1].loans[0].kind, LoanKind::Move);
    }

    #[test]
    fn extracts_drop_span_for_e0597_and_supports_all_codes() {
        let diags: Vec<CompilerDiagnosticV1> = SUPPORTED_BORROW_CODES
            .iter()
            .map(|code| CompilerDiagnosticV1 {
                code: Some((*code).to_owned()),
                level: "error".to_owned(),
                message: format!("sample `{code}` on `buf`"),
                spans: vec![DiagnosticSpanV1 {
                    file: "src/lib.rs".to_owned(),
                    line_start: 10,
                    line_end: 10,
                    col_start: 1,
                    col_end: 4,
                    label: Some("`buf` dropped here while still borrowed".to_owned()),
                    is_primary: true,
                    text: Some("}".to_owned()),
                }],
                rendered: None,
            })
            .collect();

        let graphs = extract_borrow_loan_graphs(&diags);
        assert_eq!(graphs.len(), SUPPORTED_BORROW_CODES.len());
        for g in &graphs {
            assert_eq!(g.primary_binding.as_deref(), Some("buf"));
            assert!(g.drop_span.is_some());
            assert!(g.conflict_span.is_some());
            assert!(!g.loans.is_empty());
        }
    }

    proptest! {
        #[test]
        fn diagnostic_and_loan_graph_parsers_never_panic(raw in ".*") {
            let diags = parse_rustc_json_diagnostics(&raw);
            let _ = extract_borrow_loan_graphs(&diags);
        }
    }
}
