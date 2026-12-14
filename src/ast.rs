use crate::Position;

#[derive(Clone, Copy)]
pub(crate) enum BindingKind {
    Fixed,
    Variable,
}

pub(crate) struct Name {
    pub text: String,
    pub position: Position,
}

pub(crate) enum Expression {
    Text(String),
    Name(Name),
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
