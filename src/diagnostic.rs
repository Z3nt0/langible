use std::error::Error;
use std::fmt;

#[derive(Clone, Copy, Debug)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

#[derive(Debug)]
pub enum Diagnostic {
    Syntax {
        position: Position,
        message: String,
    },
    UnknownName {
        position: Position,
        name: String,
    },
    ImmutableBinding {
        position: Position,
        name: String,
    },
    DuplicateName {
        position: Position,
        name: String,
    },
    TypeMismatch {
        position: Position,
        expected: &'static str,
        found: &'static str,
    },
}

impl Diagnostic {
    pub(crate) fn syntax(position: Position, message: impl Into<String>) -> Self {
        Self::Syntax {
            position,
            message: message.into(),
        }
    }

    pub fn position(&self) -> Position {
        match self {
            Self::Syntax { position, .. }
            | Self::UnknownName { position, .. }
            | Self::ImmutableBinding { position, .. }
            | Self::DuplicateName { position, .. }
            | Self::TypeMismatch { position, .. } => *position,
        }
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax { message, .. } => formatter.write_str(message),
            Self::UnknownName { name, .. } => write!(formatter, "unknown name '{name}'"),
            Self::ImmutableBinding { name, .. } => write!(
                formatter,
                "cannot update immutable binding '{name}'; declare it with 'var' to allow updates"
            ),
            Self::DuplicateName { name, .. } => {
                write!(formatter, "name '{name}' is already declared")
            }
            Self::TypeMismatch {
                expected, found, ..
            } => {
                write!(formatter, "expected {expected}, found {found}")
            }
        }
    }
}

impl Error for Diagnostic {}
