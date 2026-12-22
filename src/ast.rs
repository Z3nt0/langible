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
    Dictionary(KeyType, ValueType),
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum KeyType {
    Text,
    Integer,
}

impl KeyType {
    pub fn kind(self) -> Type {
        match self {
            Self::Text => Type::Text,
            Self::Integer => Type::Integer,
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum ValueType {
    Text,
    Integer,
    Boolean,
    IntegerList,
}

impl ValueType {
    pub fn kind(self) -> Type {
        match self {
            Self::Text => Type::Text,
            Self::Integer => Type::Integer,
            Self::Boolean => Type::Boolean,
            Self::IntegerList => Type::IntegerList,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum ListEnd {
    First,
    Last,
}

pub(crate) enum Update<T> {
    Add(Box<T>),
    Change(Box<T>),
    Remove,
}

impl Type {
    pub fn label(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Integer => "integer",
            Self::Boolean => "boolean",
            Self::IntegerList => "integer list",
            Self::Dictionary(KeyType::Text, ValueType::Text) => "Dictionary of Text to Text",
            Self::Dictionary(KeyType::Text, ValueType::Integer) => "Dictionary of Text to Integer",
            Self::Dictionary(KeyType::Text, ValueType::Boolean) => "Dictionary of Text to Boolean",
            Self::Dictionary(KeyType::Text, ValueType::IntegerList) => {
                "Dictionary of Text to List of Integer"
            }
            Self::Dictionary(KeyType::Integer, ValueType::Text) => "Dictionary of Integer to Text",
            Self::Dictionary(KeyType::Integer, ValueType::Integer) => {
                "Dictionary of Integer to Integer"
            }
            Self::Dictionary(KeyType::Integer, ValueType::Boolean) => {
                "Dictionary of Integer to Boolean"
            }
            Self::Dictionary(KeyType::Integer, ValueType::IntegerList) => {
                "Dictionary of Integer to List of Integer"
            }
        }
    }

    pub fn rust_type(self) -> String {
        match self {
            Self::Text => "&'static str".into(),
            Self::Integer => "i64".into(),
            Self::Boolean => "bool".into(),
            Self::IntegerList => "Vec<i64>".into(),
            Self::Dictionary(key, value) => format!(
                "Vec<({}, {})>",
                key.kind().rust_type(),
                value.kind().rust_type()
            ),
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
    ListLength(Box<Expression>),
    ListItem {
        index: Box<Expression>,
        source: Box<Expression>,
    },
    EndItem {
        end: ListEnd,
        source: Box<Expression>,
    },
    Append {
        source: Box<Expression>,
        value: Box<Expression>,
    },
    RemoveEnd {
        source: Box<Expression>,
        end: ListEnd,
    },
    EmptyDictionary(KeyType, ValueType),
    Dictionary(Vec<(Expression, Expression)>),
    Lookup {
        key: Box<Expression>,
        source: Box<Expression>,
        fallback: Box<Expression>,
    },
    HasKey {
        source: Box<Expression>,
        key: Box<Expression>,
    },
    Update {
        source: Box<Expression>,
        key: Box<Expression>,
        operation: Update<Expression>,
    },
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
            ExpressionKind::EmptyDictionary(..)
            | ExpressionKind::Text(_)
            | ExpressionKind::Integer(_)
            | ExpressionKind::Boolean(_)
            | ExpressionKind::Name(_) => 1,
            ExpressionKind::Dictionary(entries) => {
                entries
                    .iter()
                    .map(|(k, v)| k.depth.max(v.depth))
                    .max()
                    .unwrap_or(0)
                    + 1
            }
            ExpressionKind::Lookup {
                key,
                source,
                fallback,
            } => key.depth.max(source.depth).max(fallback.depth) + 1,
            ExpressionKind::HasKey { source, key } => source.depth.max(key.depth) + 1,
            ExpressionKind::Update {
                source,
                key,
                operation,
            } => {
                let depth = match operation {
                    Update::Add(value) | Update::Change(value) => value.depth,
                    Update::Remove => 0,
                };
                source.depth.max(key.depth).max(depth) + 1
            }
            ExpressionKind::List(items)
            | ExpressionKind::Call {
                arguments: items, ..
            } => items.iter().map(|item| item.depth).max().unwrap_or(0) + 1,
            ExpressionKind::ListLength(value)
            | ExpressionKind::EndItem { source: value, .. }
            | ExpressionKind::RemoveEnd { source: value, .. }
            | ExpressionKind::Negate(value)
            | ExpressionKind::Not(value) => value.depth + 1,
            ExpressionKind::ListItem { index, source } => index.depth.max(source.depth) + 1,
            ExpressionKind::Append { source, value } => source.depth.max(value.depth) + 1,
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
                ExpressionKind::HasKey { .. }
                    | ExpressionKind::Binary {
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
        value: Option<Name>,
        source: Expression,
        body: Vec<Statement>,
    },
    Return(Expression),
    Function(Function),
}
