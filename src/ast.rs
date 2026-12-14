use crate::{Diagnostic, Position};

pub(crate) const MAX_EXPRESSION_DEPTH: usize = 128;

#[derive(Clone, Copy)]
pub(crate) enum BindingKind {
    Fixed,
    Variable,
}

pub(crate) struct Name {
    pub text: String,
    pub position: Position,
}

#[derive(Clone, Copy)]
pub(crate) enum BinaryOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
}

pub(crate) struct Expression {
    pub kind: ExpressionKind,
    pub position: Position,
    depth: usize,
}

pub(crate) enum ExpressionKind {
    Text(String),
    Integer(i64),
    Name(Name),
    List(Vec<Expression>),
    Negate(Box<Expression>),
    Binary {
        left: Box<Expression>,
        operator: BinaryOperator,
        right: Box<Expression>,
    },
    Collection {
        item: Name,
        source: Box<Expression>,
        stages: Vec<Stage>,
    },
}

pub(crate) enum Stage {
    Keep(Expression),
    Transform(Expression),
    Take {
        count: Expression,
        position: Position,
    },
    Sort,
}

impl Expression {
    pub fn new(kind: ExpressionKind, position: Position) -> Result<Self, Diagnostic> {
        let depth = match &kind {
            ExpressionKind::Text(_) | ExpressionKind::Integer(_) | ExpressionKind::Name(_) => 1,
            ExpressionKind::List(items) => {
                items.iter().map(|item| item.depth).max().unwrap_or(0) + 1
            }
            ExpressionKind::Negate(value) => value.depth + 1,
            ExpressionKind::Binary { left, right, .. } => left.depth.max(right.depth) + 1,
            ExpressionKind::Collection { source, stages, .. } => {
                stages
                    .iter()
                    .map(|stage| match stage {
                        Stage::Keep(value) | Stage::Transform(value) => value.depth,
                        Stage::Take { count, .. } => count.depth,
                        Stage::Sort => 0,
                    })
                    .max()
                    .unwrap_or(0)
                    .max(source.depth)
                    + 1
            }
        };
        if depth > MAX_EXPRESSION_DEPTH {
            return Err(Diagnostic::syntax(
                position,
                "expression nesting exceeds 128 levels",
            ));
        }
        Ok(Self {
            kind,
            position,
            depth,
        })
    }
}

pub(crate) enum Statement {
    Declare {
        kind: BindingKind,
        name: Name,
        value: Expression,
    },
    Set {
        name: Name,
        value: Expression,
    },
    Show(Expression),
}
