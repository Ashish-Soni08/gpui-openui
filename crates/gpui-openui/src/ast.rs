use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

/// Complete parsed OpenUI Lang 1.0 program (possibly partial during streaming).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Program {
    /// Ordered statement map; duplicate definitions follow "last definition wins".
    /// `IndexMap` natively preserves insertion order.
    pub statements: IndexMap<String, Statement>,
    /// Declared `$variable` statements (`$name = expr`).
    pub state_declarations: IndexMap<String, Expr>,
    /// `Query(...)` statements indexed by statement name.
    pub queries: IndexMap<String, QueryDecl>,
    /// `Mutation(...)` statements indexed by statement name.
    pub mutations: IndexMap<String, MutationDecl>,
    /// Extracted host context payload from `]]>openui:context`, if present.
    pub host_context: Option<serde_json::Value>,
    /// Whether `]]>openui:end` was observed in the stored message.
    pub has_end_marker: bool,
}

impl Program {
    /// Preserved declaration order of statement names.
    pub fn statement_order(&self) -> Vec<String> {
        self.statements.keys().cloned().collect()
    }
}

/// A single top-level assignment statement (`id = Expr` or `$var = Expr`).
#[derive(Debug, Clone, PartialEq)]
pub struct Statement {
    pub id: String,
    pub kind: StatementKind,
    pub expr: Expr,
    pub line: usize,
    pub incomplete: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StatementKind {
    Component,
    State,
    Query,
    Mutation,
    Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QueryDecl {
    pub statement_id: String,
    pub tool_name: Expr,
    pub args: Expr,
    pub defaults: Option<Expr>,
    pub refresh_secs: Option<Expr>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MutationDecl {
    pub statement_id: String,
    pub tool_name: Expr,
    pub args: Expr,
}

/// OpenUI Lang 1.0 expression AST.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Expr {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Expr>),
    Object(Vec<(String, Expr)>),
    /// Reference to another statement or loop variable (`header`, `t`).
    Ref(String),
    /// Reference to a reactive state variable (`$days`).
    StateRef(String),
    /// Component call (`Card([a, b])`, `Action([...])`).
    ComponentCall {
        name: String,
        args: Vec<Expr>,
    },
    /// `@Name(args...)` built-in/custom function or action call.
    AtCall {
        name: String,
        args: Vec<Expr>,
    },
    /// Dot member access (`data.rows.title`, `o.0`, `rows.length`).
    Member {
        object: Box<Expr>,
        field: String,
    },
    /// Bracket index access (`rows[1]`, `o["k"]`, `m[1][0]`).
    Index {
        object: Box<Expr>,
        index: Box<Expr>,
    },
    /// Unary operator (`!x`, `-5`).
    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
    },
    /// Binary operator (`a + b`, `x == y`, `a && b`).
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// Ternary conditional (`cond ? then_expr : else_expr`).
    Ternary {
        condition: Box<Expr>,
        then_branch: Box<Expr>,
        else_branch: Box<Expr>,
    },
}

impl Expr {
    /// Visit each immediate child expression of this AST node in evaluation order.
    pub fn for_each_child(&self, mut f: impl FnMut(&Expr)) {
        match self {
            Expr::Null
            | Expr::Bool(_)
            | Expr::Number(_)
            | Expr::String(_)
            | Expr::Ref(_)
            | Expr::StateRef(_) => {}
            Expr::Array(items) => {
                for item in items {
                    f(item);
                }
            }
            Expr::Object(entries) => {
                for (_, val) in entries {
                    f(val);
                }
            }
            Expr::ComponentCall { args, .. } | Expr::AtCall { args, .. } => {
                for arg in args {
                    f(arg);
                }
            }
            Expr::Member { object, .. } => f(object),
            Expr::Index { object, index } => {
                f(object);
                f(index);
            }
            Expr::Unary { operand, .. } => f(operand),
            Expr::Binary { left, right, .. } => {
                f(left);
                f(right);
            }
            Expr::Ternary {
                condition,
                then_branch,
                else_branch,
            } => {
                f(condition);
                f(then_branch);
                f(else_branch);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnaryOp {
    Not,
    Neg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Neq,
    Lt,
    Lte,
    Gt,
    Gte,
    And,
    Or,
}

/// OpenUI Lang 1.0 diagnostic error codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ErrorCode {
    SyntaxError,
    NoRoot,
    RootNotComponent,
    UnknownComponent,
    UnknownFunction,
    UnknownAction,
    UnresolvedRef,
    CycleDetected,
    TypeMismatch,
    MissingRequired,
    NullRequired,
    ExcessArgs,
    InlineReserved,
    RuntimeError,
}

/// Diagnostic emitted by parser or evaluator without halting rendering.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParseError {
    pub code: ErrorCode,
    pub message: String,
    pub statement_id: Option<String>,
    pub line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub component: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

impl ParseError {
    pub fn simple(
        code: ErrorCode,
        message: impl Into<String>,
        statement_id: Option<String>,
        line: Option<usize>,
    ) -> Self {
        Self {
            code,
            message: message.into(),
            statement_id,
            line,
            source: Some("parser".into()),
            component: None,
            path: None,
        }
    }

    pub fn with_component(mut self, component: impl Into<String>) -> Self {
        self.component = Some(component.into());
        self
    }

    pub fn with_path(mut self, path: impl Into<String>) -> Self {
        self.path = Some(path.into());
        self
    }

    pub fn with_source(mut self, source: impl Into<String>) -> Self {
        self.source = Some(source.into());
        self
    }
}

/// Metadata computed for each parse pass.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ParseMeta {
    pub errors: Vec<ParseError>,
    pub unresolved: Vec<String>,
    pub orphaned: Vec<String>,
    pub incomplete: bool,
    pub statement_count: usize,
    pub parse_time_us: u64,
}

/// Output of parsing a complete or partial OpenUI Lang 1.0 document.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ParseResult {
    pub program: Program,
    pub meta: ParseMeta,
}
