use crate::{Diagnostic, Position};

pub(crate) const MAX_NESTING_DEPTH: usize = 128;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) struct FileId(pub usize);

pub(crate) const START_FILE: FileId = FileId(0);

#[derive(Clone, Copy)]
pub(crate) enum BindingKind {
    Fixed,
    Variable,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum Mark {
    Change,
    Give,
}

#[inline(never)]
pub(crate) fn look_needs_name(position: Position) -> Diagnostic {
    Diagnostic::syntax(
        position,
        "'look' needs the name of a resource; store the value with 'let' first",
    )
}

impl Mark {
    #[inline(never)]
    pub fn needs_name(self, position: Position) -> Diagnostic {
        let message = match self {
            Self::Change => {
                "'change' needs the name of a 'var' binding; store the value with 'var' first"
            }
            Self::Give => "'give' needs the name of a resource; a new value needs no 'give'",
        };
        Diagnostic::syntax(position, message)
    }

    #[inline(never)]
    pub fn unwanted_by(self, function: &str, position: Position) -> Diagnostic {
        let message = match self {
            Self::Change => {
                format!("'{function}' does not change this argument; remove 'change'")
            }
            Self::Give => format!("'{function}' only looks at this argument; remove 'give'"),
        };
        Diagnostic::syntax(position, message)
    }

    #[inline(never)]
    pub fn wanted_by(self, function: &str, name: &str, position: Position) -> Diagnostic {
        let message = match self {
            Self::Change => format!("'{function}' changes '{name}'; write 'change {name}'"),
            Self::Give => {
                format!("'{function}' takes ownership of '{name}'; write 'give {name}'")
            }
        };
        Diagnostic::syntax(position, message)
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) struct RecordId(pub u32);

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum Type {
    Text,
    Integer,
    Boolean,
    List(ItemType),
    Dictionary(KeyType, ValueType),
    Record(RecordId),
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum ItemType {
    Integer,
    Text,
    Record(RecordId),
}

impl ItemType {
    pub fn kind(self) -> Type {
        match self {
            Self::Integer => Type::Integer,
            Self::Text => Type::Text,
            Self::Record(id) => Type::Record(id),
        }
    }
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
    List(ItemType),
    Record(RecordId),
}

impl ValueType {
    pub fn kind(self) -> Type {
        match self {
            Self::Text => Type::Text,
            Self::Integer => Type::Integer,
            Self::Boolean => Type::Boolean,
            Self::List(item) => Type::List(item),
            Self::Record(id) => Type::Record(id),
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
    pub fn rust_type(self) -> String {
        match self {
            Self::Text => "&'static str".into(),
            Self::Integer => "i64".into(),
            Self::Boolean => "bool".into(),
            Self::List(item) => format!("Vec<{}>", item.kind().rust_type()),
            Self::Dictionary(key, value) => format!(
                "_NgblDictionary<{}, {}>",
                key.kind().rust_type(),
                value.kind().rust_type()
            ),
            Self::Record(RecordId(id)) => format!("_NgblRecord{id}"),
        }
    }
}

#[derive(Clone)]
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
    Marked(Mark, Name),
    Look(Name),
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
    EmptyList(ItemType),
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
    Try(Box<Try>),
    Record {
        record: RecordId,
        values: Vec<(Name, Expression)>,
    },
    Field {
        name: Name,
        source: Box<Expression>,
    },
    Collection {
        item: Name,
        source: Box<Expression>,
        stages: Vec<Stage>,
    },
}

pub(crate) struct Try {
    pub function: Name,
    pub arguments: Vec<Expression>,
    pub handler: Handler,
}

pub(crate) enum Handler {
    Fallback(Box<Expression>),
    PassOn(Position),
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

fn deepest(expressions: &[Expression]) -> usize {
    expressions
        .iter()
        .map(|expression| expression.depth)
        .max()
        .unwrap_or(0)
}

impl Expression {
    pub fn new(kind: ExpressionKind, position: Position) -> Result<Self, Diagnostic> {
        let depth = match &kind {
            ExpressionKind::EmptyList(_)
            | ExpressionKind::EmptyDictionary(..)
            | ExpressionKind::Text(_)
            | ExpressionKind::Integer(_)
            | ExpressionKind::Boolean(_)
            | ExpressionKind::Name(_)
            | ExpressionKind::Marked(..)
            | ExpressionKind::Look(_) => 1,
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
            } => deepest(items) + 1,
            ExpressionKind::Try(attempt) => {
                let fallback = match &attempt.handler {
                    Handler::Fallback(value) => value.depth,
                    Handler::PassOn(_) => 0,
                };
                deepest(&attempt.arguments).max(fallback) + 1
            }
            ExpressionKind::Record { values, .. } => {
                values
                    .iter()
                    .map(|(_, value)| value.depth)
                    .max()
                    .unwrap_or(0)
                    + 1
            }
            ExpressionKind::ListLength(value)
            | ExpressionKind::Field { source: value, .. }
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
    pub mark: Option<(Mark, Position)>,
    pub name: Name,
    pub kind: Type,
}

pub(crate) struct Function {
    pub name: Name,
    pub parameters: Vec<Parameter>,
    pub result: Type,
    pub failure: Option<RecordId>,
    pub body: Vec<Statement>,
}

pub(crate) struct Field {
    pub name: Name,
    pub kind: Type,
}

pub(crate) struct Record {
    pub id: RecordId,
    pub name: Name,
    pub fields: Vec<Field>,
    pub resource: bool,
}

#[derive(Clone, Copy)]
pub(crate) enum Place {
    List,
    Dictionary,
    Failure,
}

pub(crate) struct RecordUse {
    pub record: RecordId,
    pub place: Place,
    pub position: Position,
}

pub(crate) struct FieldUpdate {
    pub field: Name,
    pub target: Name,
    pub value: Expression,
}

pub(crate) struct Use {
    pub names: Vec<Name>,
    pub path: Name,
}

pub(crate) struct Program {
    pub uses: Vec<Use>,
    pub statements: Vec<Statement>,
    pub record_names: Vec<Name>,
    pub first_record: usize,
    pub record_uses: Vec<RecordUse>,
}

pub(crate) struct Module {
    pub file: FileId,
    pub used: Vec<FileId>,
    pub program: Program,
}

pub(crate) struct Branch {
    pub condition: Expression,
    pub body: Vec<Statement>,
}

pub(crate) enum Input {
    Argument(i64),
    File(Box<Expression>),
}

pub(crate) struct Read {
    pub position: Position,
    pub name: Name,
    pub input: Input,
    pub kind: Type,
    pub type_position: Position,
}

pub(crate) struct ForEach {
    pub item: Name,
    pub value: Option<Name>,
    pub source: Expression,
    pub body: Vec<Statement>,
}

pub(crate) struct TryHeader {
    pub position: Position,
    pub function: Name,
    pub arguments: Vec<Expression>,
    pub value: Name,
}

pub(crate) struct TryBlock {
    pub header: TryHeader,
    pub success: Vec<Statement>,
    pub problem: Option<Name>,
    pub failure: Vec<Statement>,
}

pub(crate) struct Fail {
    pub value: Expression,
    pub position: Position,
}

pub(crate) enum Statement {
    Read(Box<Read>),
    Declare {
        kind: BindingKind,
        name: Name,
        value: Expression,
    },
    Set {
        name: Name,
        value: Expression,
    },
    SetField(Box<FieldUpdate>),
    Show(Expression),
    If {
        branches: Vec<Branch>,
        else_body: Option<Vec<Statement>>,
    },
    While {
        condition: Expression,
        body: Vec<Statement>,
    },
    Repeat {
        count: Expression,
        body: Vec<Statement>,
    },
    ForEach(Box<ForEach>),
    Try(Box<TryBlock>),
    Return(Expression),
    Fail(Box<Fail>),
    Release(Name),
    Function(Function),
    Record(Record),
}
