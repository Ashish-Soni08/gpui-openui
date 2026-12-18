use indexmap::IndexMap;

use crate::ast::{ErrorCode, Expr, ParseError};
use crate::functions::is_core_builtin_function;
use crate::validation::{
    LibrarySchema, has_inline_reserved, is_literal_expr, schema_expects_component,
    value_matches_schema,
};
use crate::value::{ActionPlan, ActionStep, ElementNode, Value};

use super::eval::EvalCtx;
use crate::validation::schema_error;

impl<'a> EvalCtx<'a> {
    pub(super) fn eval_component_strict(
        &mut self,
        name: &str,
        args: &[Expr],
        lib: &'a LibrarySchema,
    ) -> Value {
        let stmt_id = self.current_stmt.clone();
        if !lib.has_component(name) {
            self.errors.push(schema_error(
                ErrorCode::UnknownComponent,
                format!("Unknown component `{name}`"),
                stmt_id,
                Some(name),
                None,
            ));
            return Value::Null;
        }

        let prop_entries = lib.component_prop_entries(name);
        if args.len() > prop_entries.len() {
            self.errors.push(schema_error(
                ErrorCode::ExcessArgs,
                format!(
                    "`{name}` accepts at most {} arguments, got {}",
                    prop_entries.len(),
                    args.len()
                ),
                stmt_id.clone(),
                Some(name),
                None,
            ));
        }

        let mut props = IndexMap::new();
        let raw_args = Vec::new();
        let mut dropped = false;

        for (idx, (prop_name, prop_schema, required)) in prop_entries.iter().enumerate() {
            let Some(arg_expr) = args.get(idx) else {
                if *required {
                    self.errors.push(schema_error(
                        ErrorCode::MissingRequired,
                        format!("Missing required prop `{prop_name}` on `{name}`"),
                        stmt_id.clone(),
                        Some(name),
                        Some(format!("/{prop_name}")),
                    ));
                    dropped = true;
                }
                continue;
            };

            let is_bindable = lib.is_bindable(name, prop_name);

            if prop_schema.get("type").and_then(serde_json::Value::as_str) == Some("array") {
                if matches!(arg_expr, Expr::Null) {
                    if *required {
                        self.errors.push(schema_error(
                            ErrorCode::NullRequired,
                            format!("Required prop `{prop_name}` on `{name}` is null"),
                            stmt_id.clone(),
                            Some(name),
                            Some(format!("/{prop_name}")),
                        ));
                        dropped = true;
                    }
                    continue;
                }

                let item_schema = prop_schema.get("items");
                let expects_comp_items =
                    item_schema.is_some_and(|is| schema_expects_component(is, lib));

                if let Expr::Array(item_exprs) = arg_expr {
                    let mut kept = Vec::new();
                    for item_expr in item_exprs {
                        if expects_comp_items && has_inline_reserved(item_expr) {
                            self.errors.push(schema_error(
                                ErrorCode::InlineReserved,
                                "Query/Mutation cannot appear inline inside a component array",
                                stmt_id.clone(),
                                Some(name),
                                Some(format!("/{prop_name}")),
                            ));
                            continue;
                        }
                        if matches!(item_expr, Expr::Null) {
                            kept.push(Value::Null);
                            continue;
                        }
                        let is_unresolved_ref = matches!(item_expr, Expr::Ref(r) if !self.loop_scope.contains_key(r) && !self.program.statements.contains_key(r));
                        if is_unresolved_ref {
                            continue;
                        }
                        let evaluated = self.eval_expr(item_expr, false);
                        if evaluated.is_null() {
                            if !expects_comp_items {
                                kept.push(Value::Null);
                            }
                            continue;
                        }
                        if expects_comp_items
                            && let Some(is) = item_schema
                            && !value_matches_schema(&evaluated, is, lib)
                        {
                            self.errors.push(schema_error(
                                ErrorCode::TypeMismatch,
                                format!("Invalid element in `{name}.{prop_name}`"),
                                stmt_id.clone(),
                                Some(name),
                                Some(format!("/{prop_name}")),
                            ));
                            continue;
                        }
                        kept.push(evaluated);
                    }
                    let arr_val = Value::Array(kept);

                    props.insert(prop_name.clone(), arr_val);
                    continue;
                }

                let evaluated = self.eval_expr(arg_expr, false);
                if let Value::Array(items) = evaluated {
                    let mut kept = Vec::with_capacity(items.len());
                    for item in items {
                        if item.is_null() {
                            if !expects_comp_items {
                                kept.push(Value::Null);
                            }
                            continue;
                        }
                        if expects_comp_items
                            && let Some(is) = item_schema
                            && !value_matches_schema(&item, is, lib)
                        {
                            self.errors.push(schema_error(
                                ErrorCode::TypeMismatch,
                                format!("Invalid element in `{name}.{prop_name}`"),
                                stmt_id.clone(),
                                Some(name),
                                Some(format!("/{prop_name}")),
                            ));
                            continue;
                        }
                        kept.push(item);
                    }
                    let arr_val = Value::Array(kept);

                    props.insert(prop_name.clone(), arr_val);
                } else if evaluated.is_null() {
                    if *required {
                        self.errors.push(schema_error(
                            ErrorCode::NullRequired,
                            format!("Required prop `{prop_name}` on `{name}` evaluated to null"),
                            stmt_id.clone(),
                            Some(name),
                            Some(format!("/{prop_name}")),
                        ));
                        dropped = true;
                    }
                } else {
                    self.errors.push(schema_error(
                        ErrorCode::TypeMismatch,
                        format!("Expected array for `{name}.{prop_name}`"),
                        stmt_id.clone(),
                        Some(name),
                        Some(format!("/{prop_name}")),
                    ));
                    if *required {
                        dropped = true;
                    }
                }
                continue;
            }

            if matches!(arg_expr, Expr::Null) {
                if *required {
                    self.errors.push(schema_error(
                        ErrorCode::NullRequired,
                        format!("Required prop `{prop_name}` on `{name}` is null"),
                        stmt_id.clone(),
                        Some(name),
                        Some(format!("/{prop_name}")),
                    ));
                    dropped = true;
                }
                continue;
            }

            let evaluated = self.eval_expr(arg_expr, is_bindable);

            if evaluated.is_null() {
                if *required {
                    dropped = true;
                }
                continue;
            }

            let is_action_list_data = matches!(&evaluated, Value::Array(items) if !items.is_empty() && items.iter().all(|v| matches!(v, Value::Action(_))))
                && prop_schema.get("$ref").and_then(serde_json::Value::as_str)
                    == Some("#/$defs/ActionExpression");

            if !is_action_list_data && !value_matches_schema(&evaluated, prop_schema, lib) {
                self.errors.push(schema_error(
                    ErrorCode::TypeMismatch,
                    format!("Type mismatch on `{name}.{prop_name}`"),
                    stmt_id.clone(),
                    Some(name),
                    Some(format!("/{prop_name}")),
                ));
                if *required {
                    dropped = true;
                }
                continue;
            }

            props.insert(prop_name.clone(), evaluated);
        }

        if dropped {
            return Value::Null;
        }

        Value::Element(ElementNode {
            component: name.to_string(),
            id: None,
            props,
            raw_args,
            partial: false,
        })
    }

    pub(super) fn eval_strict_at_call(
        &mut self,
        name: &str,
        args: &[Expr],
        lib: &'a LibrarySchema,
    ) -> Value {
        if is_core_builtin_function(name) {
            let eval_args: Vec<Value> = args.iter().map(|a| self.eval_expr(a, false)).collect();
            return self
                .registry
                .functions()
                .call(name, &eval_args)
                .and_then(Result::ok)
                .unwrap_or(Value::Null);
        }

        if let Some(param_entries) = lib.function_param_entries(name) {
            let stmt_id = self.current_stmt.clone();
            if args.len() > param_entries.len() {
                self.errors.push(schema_error(
                    ErrorCode::ExcessArgs,
                    format!("@{name} received excess arguments"),
                    stmt_id.clone(),
                    None,
                    None,
                ));
            }

            let mut eval_args = Vec::new();
            for (idx, (_pname, pschema, required)) in param_entries.iter().enumerate() {
                let Some(arg_expr) = args.get(idx) else {
                    if *required {
                        self.errors.push(schema_error(
                            ErrorCode::MissingRequired,
                            format!("@{name} missing required argument"),
                            stmt_id.clone(),
                            None,
                            None,
                        ));
                        return Value::Null;
                    }
                    eval_args.push(Value::Null);
                    continue;
                };
                let val = self.eval_expr(arg_expr, false);
                if val.is_null() {
                    if *required {
                        if matches!(arg_expr, Expr::Null) {
                            self.errors.push(schema_error(
                                ErrorCode::NullRequired,
                                format!("@{name} required argument is null"),
                                stmt_id.clone(),
                                None,
                                None,
                            ));
                        }
                        return Value::Null;
                    }
                    eval_args.push(Value::Null);
                    continue;
                }
                if !value_matches_schema(&val, pschema, lib) {
                    let code = if is_literal_expr(arg_expr) {
                        ErrorCode::TypeMismatch
                    } else {
                        ErrorCode::RuntimeError
                    };
                    self.errors.push(schema_error(
                        code,
                        format!("@{name} argument type mismatch"),
                        stmt_id.clone(),
                        None,
                        None,
                    ));
                    if *required {
                        return Value::Null;
                    }
                    eval_args.push(Value::Null);
                    continue;
                }
                eval_args.push(val);
            }

            return self.invoke_function(name, &eval_args);
        }

        if lib.actions.contains_key(name) {
            let eval_args: Vec<Value> = args.iter().map(|a| self.eval_expr(a, false)).collect();
            let pnames = lib.action_param_names(name);
            let mut params = IndexMap::new();
            for (idx, pname) in pnames.iter().enumerate() {
                if let Some(v) = eval_args.get(idx) {
                    params.insert(pname.clone(), v.clone());
                }
            }
            return Value::Action(ActionPlan {
                steps: vec![ActionStep::Custom {
                    name: name.to_string(),
                    params,
                    raw_args: eval_args,
                    lazy: Some(self.capture_lazy_exprs(args)),
                }],
            });
        }

        self.errors.push(ParseError::simple(
            ErrorCode::UnknownFunction,
            format!("Unknown function or action `@{name}`"),
            self.current_stmt.clone(),
            None,
        ));
        Value::Null
    }
}
