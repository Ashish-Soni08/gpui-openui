use std::collections::HashSet;

use crate::ast::{Expr, Program};
use crate::parser::MAX_PARSE_DEPTH;

/// Shared orphan predicate used by both `analyze_references_for_entry` and `merge_programs`.
pub(crate) fn is_orphan_candidate(
    key: &str,
    entry_id: &str,
    reachable: &HashSet<String>,
    program: &Program,
) -> bool {
    key != entry_id
        && !key.starts_with('$')
        && !reachable.contains(key)
        && !program.queries.contains_key(key)
        && !program.mutations.contains_key(key)
}

pub(crate) fn analyze_references(program: &Program) -> (Vec<String>, Vec<String>) {
    let entry = if program.statements.contains_key("root") {
        Some("root")
    } else {
        None
    };
    analyze_references_for_entry(program, entry)
}

/// Analyze unresolved references and orphaned statements for a given entry statement.
pub fn analyze_references_for_entry(
    program: &Program,
    entry: Option<&str>,
) -> (Vec<String>, Vec<String>) {
    let mut unresolved = Vec::new();
    let mut unresolved_seen = HashSet::new();

    for stmt in program.statements.values() {
        let mut loop_vars = HashSet::new();
        collect_unresolved(
            &stmt.expr,
            program,
            &mut loop_vars,
            &mut unresolved,
            &mut unresolved_seen,
            0,
        );
    }

    let orphaned = if let Some(entry_id) = entry {
        let reachable = collect_reachable(program, entry_id);
        program
            .statements
            .keys()
            .filter(|k| is_orphan_candidate(k, entry_id, &reachable, program))
            .cloned()
            .collect()
    } else {
        Vec::new()
    };

    (unresolved, orphaned)
}

fn collect_unresolved(
    expr: &Expr,
    program: &Program,
    loop_vars: &mut HashSet<String>,
    out: &mut Vec<String>,
    seen: &mut HashSet<String>,
    depth: usize,
) {
    if depth >= MAX_PARSE_DEPTH {
        return;
    }
    match expr {
        Expr::Ref(name) => {
            if !loop_vars.contains(name)
                && !program.statements.contains_key(name)
                && seen.insert(name.clone())
            {
                out.push(name.clone());
            }
        }
        Expr::AtCall { name, args } if name == "Each" && args.len() >= 3 => {
            collect_unresolved(&args[0], program, loop_vars, out, seen, depth + 1);
            let inserted = if let Expr::String(var) = &args[1] {
                if loop_vars.insert(var.clone()) {
                    Some(var.clone())
                } else {
                    None
                }
            } else {
                None
            };
            collect_unresolved(&args[2], program, loop_vars, out, seen, depth + 1);
            if let Some(v) = inserted {
                loop_vars.remove(&v);
            }
        }
        _ => expr.for_each_child(|child| {
            collect_unresolved(child, program, loop_vars, out, seen, depth + 1);
        }),
    }
}

/// Collect all `$variable` names referenced anywhere in a `Program` (for auto-declaration).
pub fn collect_referenced_state_vars(program: &Program) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for stmt in program.statements.values() {
        collect_state_vars_expr(&stmt.expr, program, &mut out, &mut seen, 0);
    }
    out
}

fn collect_state_vars_expr(
    expr: &Expr,
    program: &Program,
    out: &mut Vec<String>,
    seen: &mut HashSet<String>,
    depth: usize,
) {
    if depth >= MAX_PARSE_DEPTH {
        return;
    }
    if let Expr::StateRef(name) = expr {
        let full = format!("${name}");
        if !program.queries.contains_key(&full)
            && !program.mutations.contains_key(&full)
            && seen.insert(name.clone())
        {
            out.push(name.clone());
        }
        return;
    }
    expr.for_each_child(|child| {
        collect_state_vars_expr(child, program, out, seen, depth + 1);
    });
}

pub(crate) fn collect_reachable(program: &Program, entry: &str) -> HashSet<String> {
    let mut visited = HashSet::new();
    let mut stack = vec![entry.to_string()];

    while let Some(id) = stack.pop() {
        if !visited.insert(id.clone()) {
            continue;
        }
        if let Some(stmt) = program.statements.get(&id) {
            let mut refs = Vec::new();
            collect_refs(&stmt.expr, &mut refs, 0);
            for r in refs {
                if !visited.contains(&r) {
                    stack.push(r);
                }
            }
        }
    }

    visited
}

fn collect_refs(expr: &Expr, out: &mut Vec<String>, depth: usize) {
    if depth >= MAX_PARSE_DEPTH {
        return;
    }
    match expr {
        Expr::Ref(name) => out.push(name.clone()),
        Expr::StateRef(name) => out.push(format!("${name}")),
        _ => expr.for_each_child(|child| collect_refs(child, out, depth + 1)),
    }
}
