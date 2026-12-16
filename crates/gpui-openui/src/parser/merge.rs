use crate::ast::{BinaryOp, Expr, Program, UnaryOp};
use crate::parser::analysis::{collect_reachable, is_orphan_candidate};
use crate::value::format_number;

/// Merge an incremental patch program onto a base program (OpenUI Lang 1.0 editing semantics):
/// - Existing statements reassigned in `patch` are replaced in place (preserving declaration order).
/// - Statements assigned to `null` (including `$state = null`) are deleted.
/// - When `root` exists, unreachable non-state statements are garbage-collected.
/// - When `root` does NOT exist, no garbage collection runs (per `editing/006-no-root-statement-no-gc`).
pub fn merge_programs(base: &Program, patch: &Program) -> Program {
    let mut merged = base.clone();

    for (name, stmt) in &patch.statements {
        if matches!(stmt.expr, Expr::Null) {
            merged.statements.shift_remove(name);
            merged.queries.shift_remove(name);
            merged.mutations.shift_remove(name);
            if let Some(raw_state) = name.strip_prefix('$') {
                merged.state_declarations.shift_remove(raw_state);
            }
        } else {
            merged.statements.insert(name.clone(), stmt.clone());
            if let Some(raw_state) = name.strip_prefix('$') {
                if let Some(expr) = patch.state_declarations.get(raw_state) {
                    merged
                        .state_declarations
                        .insert(raw_state.to_string(), expr.clone());
                } else {
                    merged.state_declarations.shift_remove(raw_state);
                }
            }
            if let Some(q) = patch.queries.get(name) {
                merged.queries.insert(name.clone(), q.clone());
            } else {
                merged.queries.shift_remove(name);
            }
            if let Some(m) = patch.mutations.get(name) {
                merged.mutations.insert(name.clone(), m.clone());
            } else {
                merged.mutations.shift_remove(name);
            }
        }
    }

    if merged.statements.contains_key("root") {
        let reachable = collect_reachable(&merged, "root");
        let to_remove: Vec<String> = merged
            .statements
            .keys()
            .filter(|k| is_orphan_candidate(k, "root", &reachable, &merged))
            .cloned()
            .collect();
        for key in to_remove {
            merged.statements.shift_remove(&key);
        }
    }

    merged
}

/// Format a parsed `Program` back into valid OpenUI Lang 1.0 source lines.
pub fn format_program(program: &Program) -> String {
    let mut out = String::new();
    for (id, stmt) in &program.statements {
        out.push_str(id);
        out.push_str(" = ");
        out.push_str(&format_expr(&stmt.expr, 0));
        out.push('\n');
    }
    out
}

fn format_expr(expr: &Expr, depth: usize) -> String {
    if depth >= 128 {
        return "null".into();
    }
    match expr {
        Expr::Null => "null".into(),
        Expr::Bool(b) => b.to_string(),
        Expr::Number(n) => format_number(*n),
        Expr::String(s) => serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into()),
        Expr::Array(items) => {
            let parts: Vec<String> = items.iter().map(|i| format_expr(i, depth + 1)).collect();
            format!("[{}]", parts.join(", "))
        }
        Expr::Object(entries) => {
            let parts: Vec<String> = entries
                .iter()
                .map(|(k, v)| {
                    let key = serde_json::to_string(k).unwrap_or_else(|_| format!("\"{k}\""));
                    format!("{key}: {}", format_expr(v, depth + 1))
                })
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
        Expr::Ref(name) => name.clone(),
        Expr::StateRef(name) => format!("${name}"),
        Expr::ComponentCall { name, args } => {
            let parts: Vec<String> = args.iter().map(|a| format_expr(a, depth + 1)).collect();
            format!("{name}({})", parts.join(", "))
        }
        Expr::AtCall { name, args } => {
            let parts: Vec<String> = args.iter().map(|a| format_expr(a, depth + 1)).collect();
            format!("@{name}({})", parts.join(", "))
        }
        Expr::Member { object, field } => {
            format!("{}.{field}", format_expr_atom(object, depth + 1))
        }
        Expr::Index { object, index } => {
            format!(
                "{}[{}]",
                format_expr_atom(object, depth + 1),
                format_expr(index, depth + 1)
            )
        }
        Expr::Unary { op, operand } => {
            let sym = match op {
                UnaryOp::Not => "!",
                UnaryOp::Neg => "-",
            };
            format!("({sym}{})", format_expr_atom(operand, depth + 1))
        }
        Expr::Binary { op, left, right } => {
            let sym = match op {
                BinaryOp::Add => "+",
                BinaryOp::Sub => "-",
                BinaryOp::Mul => "*",
                BinaryOp::Div => "/",
                BinaryOp::Mod => "%",
                BinaryOp::Eq => "==",
                BinaryOp::Neq => "!=",
                BinaryOp::Lt => "<",
                BinaryOp::Lte => "<=",
                BinaryOp::Gt => ">",
                BinaryOp::Gte => ">=",
                BinaryOp::And => "&&",
                BinaryOp::Or => "||",
            };
            format!(
                "({} {sym} {})",
                format_expr(left, depth + 1),
                format_expr(right, depth + 1)
            )
        }
        Expr::Ternary {
            condition,
            then_branch,
            else_branch,
        } => {
            format!(
                "({} ? {} : {})",
                format_expr(condition, depth + 1),
                format_expr(then_branch, depth + 1),
                format_expr(else_branch, depth + 1)
            )
        }
    }
}

fn format_expr_atom(expr: &Expr, depth: usize) -> String {
    match expr {
        Expr::Binary { .. } | Expr::Ternary { .. } | Expr::Unary { .. } => {
            format!("({})", format_expr(expr, depth))
        }
        _ => format_expr(expr, depth),
    }
}
