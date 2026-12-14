use crate::{Diagnostic, Position};

pub(crate) const MAX_NESTING_DEPTH: usize = 128;

#[derive(Clone, Copy)]
pub(crate) enum BindingKind {
    Fixed,
    Variable,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum Type {
    Text,
    Integer,
    Boolean,
    IntegerList,
}

impl Type {
    pub fn label(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Integer => "integer",
            Self::Boolean => "boolean",
            Self::IntegerList => "integer list",
        }
    }

    pub fn rust_type(self) -> &'static str {
        match self {
            Self::Text => "&'static str",
            Self::Integer => "i64",
            Self::Boolean => "bool",
            Self::IntegerList => "Vec<i64>",
        }
    }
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
    And,
    Or,
}

pub(crate) struct Expression {
    pub kind: ExpressionKind,
    pub position: Position,
    depth: usize,
    grouped: bool,
}

pub(crate) enum ExpressionKind {
    Text(String),
    Integer(i64),
    Boolean(bool),
    Name(Name),
    List(Vec<Expression>),
    Negate(Box<Expression>),
    Not(Box<Expression>),
    Binary {
        left: Box<Expression>,
        operator: BinaryOperator,
        right: Box<Expression>,
    },
    Call {
        name: Name,
        arguments: Vec<Expression>,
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
            ExpressionKind::Text(_)
            | ExpressionKind::Integer(_)
            | ExpressionKind::Boolean(_)
            | ExpressionKind::Name(_) => 1,
            ExpressionKind::List(items)
            | ExpressionKind::Call {
                arguments: items, ..
            } => items.iter().map(|item| item.depth).max().unwrap_or(0) + 1,
            ExpressionKind::Negate(value) | ExpressionKind::Not(value) => value.depth + 1,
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
        if depth > MAX_NESTING_DEPTH {
            return Err(Diagnostic::syntax(
                position,
                "expression nesting exceeds 128 levels",
            ));
        }
        Ok(Self {
            kind,
            position,
            depth,
            grouped: false,
        })
    }

    pub fn into_grouped(mut self) -> Self {
        self.grouped = true;
        self
    }

    pub fn is_ungrouped_comparison(&self) -> bool {
        !self.grouped
            && matches!(
                self.kind,
                ExpressionKind::Binary {
                    operator: BinaryOperator::Equal
                        | BinaryOperator::NotEqual
                        | BinaryOperator::Less
                        | BinaryOperator::LessEqual
                        | BinaryOperator::Greater
                        | BinaryOperator::GreaterEqual,
                    ..
                }
            )
    }

    pub fn is_ungrouped_and(&self) -> bool {
        !self.grouped
            && matches!(
                self.kind,
                ExpressionKind::Binary {
                    operator: BinaryOperator::And,
                    ..
                }
            )
    }
}

pub(crate) struct Parameter {
    pub name: Name,
    pub kind: Type,
}

pub(crate) struct Function {
    pub name: Name,
    pub parameters: Vec<Parameter>,
    pub result: Type,
    pub body: Vec<Statement>,
}

pub(crate) struct Branch {
    pub condition: Expression,
    pub body: Vec<Statement>,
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
    If {
        branches: Vec<Branch>,
        else_body: Option<Vec<Statement>>,
    },
    While {
        condition: Expression,
        body: Vec<Statement>,
    },
    ForEach {
        item: Name,
        source: Expression,
        body: Vec<Statement>,
    },
    Return(Expression),
    Function(Function),
}
