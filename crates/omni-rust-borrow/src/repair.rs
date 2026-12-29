//! Idiom-ordered structural repair ranking and deterministic patch synthesis
//! for [`BorrowLoanGraphV1`] conflicts.
//!
//! Non-`.clone()` structural repairs are always ranked strictly ahead of
//! [`RepairStrategy::CloneFallback`] (`idiom_cost = 95`, `idiom_penalty = true`).

use omni_rust_core::schema::{BorrowLoanGraphV1, BorrowRepairCandidateV1, RepairStrategy};

/// Canonical idiom cost for a given [`RepairStrategy`].
#[must_use]
pub const fn strategy_idiom_cost(strategy: RepairStrategy) -> u8 {
    match strategy {
        RepairStrategy::ScopeNarrowing => 10,
        RepairStrategy::SplitFieldBorrow => 20,
        RepairStrategy::ReturnOwnedOrTake => 30,
        RepairStrategy::ArenaOrIndexHandle => 40,
        RepairStrategy::CowBorrow => 50,
        RepairStrategy::CloneFallback => 95,
    }
}

/// Ranks candidate structural repairs for `graph`, optionally synthesizing
/// deterministic `patched_source` suggestions from `source`.
///
/// Guarantees that at least one non-`.clone()` structural repair appears
/// strictly before [`RepairStrategy::CloneFallback`] for every error code, and
/// that `CloneFallback` always carries `idiom_cost = 95` and `idiom_penalty = true`.
#[must_use]
pub fn rank_repairs(
    graph: &BorrowLoanGraphV1,
    source: Option<&str>,
) -> Vec<BorrowRepairCandidateV1> {
    let binding = graph.primary_binding.as_deref().unwrap_or("value");
    let strategies = strategies_for_error(graph.error_code.as_str());

    let mut candidates: Vec<BorrowRepairCandidateV1> = strategies
        .into_iter()
        .map(|strategy| {
            let idiom_cost = strategy_idiom_cost(strategy);
            let idiom_penalty = matches!(strategy, RepairStrategy::CloneFallback);
            let (title, rationale) =
                describe_strategy(graph.error_code.as_str(), strategy, binding);
            let patched_source =
                source.and_then(|src| synthesize_patch(graph, strategy, binding, src));
            BorrowRepairCandidateV1 {
                strategy,
                rank: 0,
                idiom_cost,
                idiom_penalty,
                title,
                rationale,
                patched_source,
                compiles_verified: None,
            }
        })
        .collect();

    // Stable canonical order: lowest idiom_cost first, with CloneFallback guaranteed last.
    candidates.sort_by_key(|c| (c.idiom_cost, c.idiom_penalty));
    for (idx, candidate) in candidates.iter_mut().enumerate() {
        candidate.rank = (idx as u8).saturating_add(1);
    }
    candidates
}

fn strategies_for_error(code: &str) -> Vec<RepairStrategy> {
    match code {
        "E0382" => vec![
            RepairStrategy::ScopeNarrowing,
            RepairStrategy::ReturnOwnedOrTake,
            RepairStrategy::CowBorrow,
            RepairStrategy::CloneFallback,
        ],
        "E0499" => vec![
            RepairStrategy::ScopeNarrowing,
            RepairStrategy::SplitFieldBorrow,
            RepairStrategy::ArenaOrIndexHandle,
            RepairStrategy::CloneFallback,
        ],
        "E0502" => vec![
            RepairStrategy::ScopeNarrowing,
            RepairStrategy::SplitFieldBorrow,
            RepairStrategy::CowBorrow,
            RepairStrategy::CloneFallback,
        ],
        "E0505" => vec![
            RepairStrategy::ScopeNarrowing,
            RepairStrategy::ReturnOwnedOrTake,
            RepairStrategy::ArenaOrIndexHandle,
            RepairStrategy::CloneFallback,
        ],
        "E0506" => vec![
            RepairStrategy::ScopeNarrowing,
            RepairStrategy::SplitFieldBorrow,
            RepairStrategy::ReturnOwnedOrTake,
            RepairStrategy::CloneFallback,
        ],
        "E0507" => vec![
            RepairStrategy::SplitFieldBorrow,
            RepairStrategy::ReturnOwnedOrTake,
            RepairStrategy::CowBorrow,
            RepairStrategy::CloneFallback,
        ],
        "E0515" => vec![
            RepairStrategy::ReturnOwnedOrTake,
            RepairStrategy::ArenaOrIndexHandle,
            RepairStrategy::CowBorrow,
            RepairStrategy::CloneFallback,
        ],
        "E0597" => vec![
            RepairStrategy::ScopeNarrowing,
            RepairStrategy::ReturnOwnedOrTake,
            RepairStrategy::ArenaOrIndexHandle,
            RepairStrategy::CloneFallback,
        ],
        "E0106" | "E0621" => vec![
            RepairStrategy::ScopeNarrowing,
            RepairStrategy::ReturnOwnedOrTake,
            RepairStrategy::CowBorrow,
            RepairStrategy::CloneFallback,
        ],
        _ => vec![
            RepairStrategy::ScopeNarrowing,
            RepairStrategy::SplitFieldBorrow,
            RepairStrategy::ReturnOwnedOrTake,
            RepairStrategy::CloneFallback,
        ],
    }
}

fn describe_strategy(code: &str, strategy: RepairStrategy, binding: &str) -> (String, String) {
    match strategy {
        RepairStrategy::ScopeNarrowing => (
            format!("Narrow borrow/move scope for `{binding}`"),
            format!(
                "For {code}, borrow `{binding}` by shared reference or reorder/block statements so the prior loan ends before the conflicting access."
            ),
        ),
        RepairStrategy::SplitFieldBorrow => (
            format!("Split disjoint borrows on `{binding}`"),
            format!(
                "For {code}, borrow distinct fields directly (or use `split_at_mut` for slices) instead of holding an overlapping borrow across all of `{binding}`."
            ),
        ),
        RepairStrategy::ReturnOwnedOrTake => (
            format!("Return owned value or take `{binding}`"),
            format!(
                "For {code}, transfer ownership cleanly by returning an owned type or extracting via `Option::take` / `core::mem::take` / `core::mem::replace`."
            ),
        ),
        RepairStrategy::ArenaOrIndexHandle => (
            format!("Use arena or typed index handles for `{binding}`"),
            format!(
                "For {code}, replace long-lived or overlapping references into `{binding}` with typed integer indices into a contiguous owner/arena."
            ),
        ),
        RepairStrategy::CowBorrow => (
            format!("Use `Cow<'_, T>` for `{binding}`"),
            format!(
                "For {code}, return or pass `std::borrow::Cow` so read-only paths stay zero-allocation and owned storage is materialized only on mutation."
            ),
        ),
        RepairStrategy::CloneFallback => (
            format!("Clone `{binding}` (last-resort fallback)"),
            format!(
                "Last-resort fallback for {code}: `.clone()` breaks aliasing on `{binding}` at the cost of extra allocation/copying and an idiom penalty."
            ),
        ),
    }
}

fn synthesize_patch(
    graph: &BorrowLoanGraphV1,
    strategy: RepairStrategy,
    binding: &str,
    source: &str,
) -> Option<String> {
    match (graph.error_code.as_str(), strategy) {
        ("E0382", RepairStrategy::ScopeNarrowing) => patch_e0382_borrow_arg(source, binding),
        ("E0382", RepairStrategy::CloneFallback) => patch_e0382_clone_arg(source, binding),
        ("E0502", RepairStrategy::ScopeNarrowing) => patch_e0502_reorder_read(source, binding),
        ("E0499", RepairStrategy::ScopeNarrowing) => patch_e0499_reorder_first_mut(source, binding),
        ("E0515", RepairStrategy::ReturnOwnedOrTake) => patch_e0515_return_owned(source, binding),
        _ => None,
    }
}

/// Rewrites a simple call passing `binding` by value (e.g., `consume(s);`) to
/// borrow it instead (`consume(&s);`) when a subsequent reuse caused `E0382`.
fn patch_e0382_borrow_arg(source: &str, binding: &str) -> Option<String> {
    let exact_arg = format!("({binding})");
    let replaced_arg = format!("(&{binding})");
    let mut lines: Vec<String> = source.lines().map(str::to_owned).collect();
    for line in &mut lines {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") || trimmed.starts_with("fn ") {
            continue;
        }
        if let Some(pos) = line.find(&exact_arg) {
            let prefix = line.get(..pos)?;
            if prefix.ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_') {
                line.replace_range(pos..pos + exact_arg.len(), &replaced_arg);
                return Some(join_preserving_trailing_newline(source, &lines));
            }
        }
    }
    None
}

/// Rewrites a simple move call `consume(s)` to `consume(s.clone())` as a
/// last-resort `E0382` fallback.
fn patch_e0382_clone_arg(source: &str, binding: &str) -> Option<String> {
    let exact_arg = format!("({binding})");
    let replaced_arg = format!("({binding}.clone())");
    let mut lines: Vec<String> = source.lines().map(str::to_owned).collect();
    for line in &mut lines {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") || trimmed.starts_with("fn ") {
            continue;
        }
        if let Some(pos) = line.find(&exact_arg) {
            let prefix = line.get(..pos)?;
            if prefix.ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_') {
                line.replace_range(pos..pos + exact_arg.len(), &replaced_arg);
                return Some(join_preserving_trailing_newline(source, &lines));
            }
        }
    }
    None
}

/// Reorders a simple immutable-borrow read that occurs right after a mutation
/// of `binding` so the shared loan ends before the mutable borrow begins (`E0502`).
fn patch_e0502_reorder_read(source: &str, binding: &str) -> Option<String> {
    let mut lines: Vec<String> = source.lines().map(str::to_owned).collect();
    let borrow_pat = format!("&{binding}");
    let mut_call_pat = format!("{binding}.");
    let mut_ref_pat = format!("&mut {binding}");

    let borrow_idx = lines.iter().position(|l| {
        let t = l.trim_start();
        !t.starts_with("//")
            && t.starts_with("let ")
            && l.contains(&borrow_pat)
            && !l.contains(&mut_ref_pat)
    })?;
    let borrower = extract_let_binding_name(lines.get(borrow_idx)?)?;

    let mut_idx = lines
        .iter()
        .enumerate()
        .skip(borrow_idx + 1)
        .find_map(|(i, l)| {
            let t = l.trim_start();
            if !t.starts_with("//")
                && (l.contains(&mut_ref_pat) || l.contains(&mut_call_pat))
                && !l.contains(&borrower)
            {
                Some(i)
            } else {
                None
            }
        })?;

    let use_idx = lines
        .iter()
        .enumerate()
        .skip(mut_idx + 1)
        .find_map(|(i, l)| {
            let t = l.trim_start();
            if !t.starts_with("//") && contains_ident_token(l, &borrower) {
                Some(i)
            } else {
                None
            }
        })?;

    if use_idx > mut_idx
        && lines
            .get(use_idx)
            .is_some_and(|l| l.trim_end().ends_with(';'))
    {
        let use_line = lines.remove(use_idx);
        lines.insert(mut_idx, use_line);
        return Some(join_preserving_trailing_newline(source, &lines));
    }
    None
}

/// Reorders a use of the first mutable borrow ahead of creating the second
/// mutable borrow on `binding` so NLL closes the first loan cleanly (`E0499`).
fn patch_e0499_reorder_first_mut(source: &str, binding: &str) -> Option<String> {
    let mut lines: Vec<String> = source.lines().map(str::to_owned).collect();
    let mut_pat = format!("&mut {binding}");

    let mut_lines: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter_map(|(i, l)| {
            let t = l.trim_start();
            if !t.starts_with("//") && t.starts_with("let ") && l.contains(&mut_pat) {
                Some(i)
            } else {
                None
            }
        })
        .collect();

    if mut_lines.len() < 2 {
        return None;
    }
    let first_idx = mut_lines[0];
    let second_idx = mut_lines[1];
    let first_name = extract_let_binding_name(lines.get(first_idx)?)?;
    let second_name = extract_let_binding_name(lines.get(second_idx)?)?;

    let first_use_after_second =
        lines
            .iter()
            .enumerate()
            .skip(second_idx + 1)
            .find_map(|(i, l)| {
                let t = l.trim_start();
                if !t.starts_with("//")
                    && contains_ident_token(l, &first_name)
                    && !contains_ident_token(l, &second_name)
                    && t.ends_with(';')
                {
                    Some(i)
                } else {
                    None
                }
            })?;

    let moved_line = lines.remove(first_use_after_second);
    lines.insert(second_idx, moved_line);
    Some(join_preserving_trailing_newline(source, &lines))
}

/// Converts a simple trailing `&binding` return expression to owned `binding` (`E0515`).
fn patch_e0515_return_owned(source: &str, binding: &str) -> Option<String> {
    let mut lines: Vec<String> = source.lines().map(str::to_owned).collect();
    let ref_expr = format!("&{binding}");
    let return_ref = format!("return &{binding};");
    for line in &mut lines {
        let trimmed = line.trim();
        if trimmed == ref_expr {
            let indent_len = line.len().saturating_sub(line.trim_start().len());
            let indent = line.get(..indent_len)?.to_owned();
            *line = format!("{indent}{binding}");
            return Some(join_preserving_trailing_newline(source, &lines));
        }
        if trimmed == return_ref {
            let indent_len = line.len().saturating_sub(line.trim_start().len());
            let indent = line.get(..indent_len)?.to_owned();
            *line = format!("{indent}return {binding};");
            return Some(join_preserving_trailing_newline(source, &lines));
        }
    }
    None
}

fn extract_let_binding_name(line: &str) -> Option<String> {
    let after_let = line.trim_start().strip_prefix("let ")?.trim_start();
    let after_mut = after_let.strip_prefix("mut ").unwrap_or(after_let);
    let end = after_mut
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(after_mut.len());
    let name = after_mut.get(..end)?;
    if name.is_empty() {
        None
    } else {
        Some(name.to_owned())
    }
}

fn contains_ident_token(line: &str, ident: &str) -> bool {
    let mut start = 0usize;
    while let Some(rel) = line.get(start..).and_then(|s| s.find(ident)) {
        let pos = start + rel;
        let end = pos + ident.len();
        let left_ok = pos == 0
            || line
                .as_bytes()
                .get(pos - 1)
                .is_none_or(|b| !(b.is_ascii_alphanumeric() || *b == b'_'));
        let right_ok = line
            .as_bytes()
            .get(end)
            .is_none_or(|b| !(b.is_ascii_alphanumeric() || *b == b'_'));
        if left_ok && right_ok {
            return true;
        }
        start = end.max(pos + 1);
    }
    false
}

fn join_preserving_trailing_newline(original: &str, lines: &[String]) -> String {
    let mut joined = lines.join("\n");
    if original.ends_with('\n') {
        joined.push('\n');
    }
    joined
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loan_graph::SUPPORTED_BORROW_CODES;
    use proptest::prelude::*;

    fn synthetic_graph(code: &str, binding: &str) -> BorrowLoanGraphV1 {
        BorrowLoanGraphV1 {
            error_code: code.to_owned(),
            primary_binding: Some(binding.to_owned()),
            message: format!("synthetic {code} for `{binding}`"),
            loans: Vec::new(),
            conflict_span: None,
            drop_span: None,
            summary: format!("{code} on `{binding}`"),
        }
    }

    #[test]
    fn ranks_non_clone_strictly_ahead_of_clone_for_all_supported_codes() {
        for &code in SUPPORTED_BORROW_CODES {
            let graph = synthetic_graph(code, "buf");
            let ranked = rank_repairs(&graph, None);
            assert!(ranked.len() >= 2, "expected multiple candidates for {code}");

            let clone_idx = ranked
                .iter()
                .position(|c| c.strategy == RepairStrategy::CloneFallback)
                .expect("CloneFallback must be included");
            assert!(
                clone_idx > 0,
                "structural repair must precede CloneFallback for {code}"
            );
            assert_eq!(
                clone_idx,
                ranked.len() - 1,
                "CloneFallback must rank last for {code}"
            );

            let clone = &ranked[clone_idx];
            assert_eq!(clone.idiom_cost, 95);
            assert!(clone.idiom_penalty);

            for (i, cand) in ranked[..clone_idx].iter().enumerate() {
                assert!(!cand.idiom_penalty);
                assert!(cand.idiom_cost < clone.idiom_cost);
                assert_eq!(cand.rank, (i + 1) as u8);
            }
            assert_eq!(clone.rank, ranked.len() as u8);
        }
    }

    #[test]
    fn synthesizes_patches_for_e0382_e0502_e0499_e0515() {
        let e0382_src = "fn f(s: String) {\n    take(s);\n    println!(\"{s}\");\n}\n";
        let e0382 = rank_repairs(&synthetic_graph("E0382", "s"), Some(e0382_src));
        assert_eq!(
            e0382[0].patched_source.as_deref(),
            Some("fn f(s: String) {\n    take(&s);\n    println!(\"{s}\");\n}\n")
        );
        assert_eq!(
            e0382.last().and_then(|c| c.patched_source.as_deref()),
            Some("fn f(s: String) {\n    take(s.clone());\n    println!(\"{s}\");\n}\n")
        );

        let e0502_src = "fn f(data: &mut Vec<i32>) {\n    let r = &data[0];\n    data.push(1);\n    println!(\"{r}\");\n}\n";
        let e0502 = rank_repairs(&synthetic_graph("E0502", "data"), Some(e0502_src));
        let patched_502 = e0502[0].patched_source.as_deref().unwrap();
        assert!(patched_502.find("println!").unwrap() < patched_502.find("data.push").unwrap());

        let e0499_src = "fn f(x: &mut i32) {\n    let a = &mut x;\n    let b = &mut x;\n    *a += 1;\n    *b += 2;\n}\n";
        let e0499 = rank_repairs(&synthetic_graph("E0499", "x"), Some(e0499_src));
        let patched_499 = e0499[0].patched_source.as_deref().unwrap();
        assert!(patched_499.find("*a += 1;").unwrap() < patched_499.find("let b =").unwrap());

        let e0515_src = "fn f() -> &String {\n    let s = String::new();\n    &s\n}\n";
        let e0515 = rank_repairs(&synthetic_graph("E0515", "s"), Some(e0515_src));
        assert_eq!(
            e0515[0].patched_source.as_deref(),
            Some("fn f() -> &String {\n    let s = String::new();\n    s\n}\n")
        );
    }

    proptest! {
        #[test]
        fn clone_fallback_is_always_last_and_penalized(
            code in "[A-Z][0-9]{4}",
            binding in "[a-z][a-z0-9_]{0,12}",
        ) {
            let graph = synthetic_graph(&code, &binding);
            let ranked = rank_repairs(&graph, None);
            prop_assert!(ranked.len() >= 2);
            let last = ranked.last().unwrap();
            prop_assert_eq!(last.strategy, RepairStrategy::CloneFallback);
            prop_assert_eq!(last.idiom_cost, 95);
            prop_assert!(last.idiom_penalty);
            for window in ranked.windows(2) {
                prop_assert!(window[0].idiom_cost <= window[1].idiom_cost);
                prop_assert!(window[0].rank < window[1].rank);
            }
            for earlier in &ranked[..ranked.len() - 1] {
                prop_assert!(!earlier.idiom_penalty);
                prop_assert!(earlier.idiom_cost < 95);
            }
        }
    }
}
