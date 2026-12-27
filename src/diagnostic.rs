use std::error::Error;
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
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
        expected: Box<str>,
        found: Box<str>,
    },
    UnknownFunction {
        position: Position,
        name: String,
    },
    UnknownRecord {
        position: Position,
        name: String,
    },
    ArgumentCount {
        position: Position,
        name: String,
        expected: usize,
        found: usize,
    },
    MissingReturn {
        position: Position,
        name: String,
        can_fail: bool,
    },
    RetiredComparison {
        position: Position,
        negated: bool,
    },
}

impl Diagnostic {
    pub(crate) fn syntax(position: Position, message: impl Into<String>) -> Self {
        Self::Syntax {
            position,
            message: message.into(),
        }
    }

    pub(crate) fn missing_file(position: Position, path: &str) -> Self {
        Self::syntax(position, format!("cannot find file '{path}'"))
    }

    pub fn position(&self) -> Position {
        match self {
            Self::Syntax { position, .. }
            | Self::UnknownName { position, .. }
            | Self::ImmutableBinding { position, .. }
            | Self::DuplicateName { position, .. }
            | Self::TypeMismatch { position, .. }
            | Self::UnknownFunction { position, .. }
            | Self::UnknownRecord { position, .. }
            | Self::ArgumentCount { position, .. }
            | Self::MissingReturn { position, .. }
            | Self::RetiredComparison { position, .. } => *position,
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
                "cannot update immutable binding '{name}'; declare it with 'var' or 'Let ... start at' to allow updates"
            ),
            Self::DuplicateName { name, .. } => {
                write!(formatter, "name '{name}' is already declared")
            }
            Self::TypeMismatch {
                expected, found, ..
            } => {
                write!(formatter, "expected {expected}, found {found}")
            }
            Self::UnknownFunction { name, .. } => write!(formatter, "unknown function '{name}'"),
            Self::UnknownRecord { name, .. } => {
                write!(formatter, "unknown record '{name}'")?;
                match built_in_type_like(name) {
                    Some(meant) => write!(formatter, "; did you mean '{meant}'?"),
                    None => Ok(()),
                }
            }
            Self::ArgumentCount {
                name,
                expected,
                found,
                ..
            } => write!(
                formatter,
                "function '{name}' expects {expected} arguments, found {found}"
            ),
            Self::MissingReturn { name, can_fail, .. } => {
                write!(
                    formatter,
                    "function '{name}' may finish without returning a value; every path must end with 'return'"
                )?;
                if *can_fail {
                    formatter.write_str(" or 'fail with'")?;
                }
                Ok(())
            }
            Self::RetiredComparison { negated: false, .. } => {
                formatter.write_str("'==' is not used for equality; write 'a is b'")
            }
            Self::RetiredComparison { negated: true, .. } => {
                formatter.write_str("'!=' is not used for inequality; write 'a is not b'")
            }
        }
    }
}

impl Error for Diagnostic {}

fn built_in_type_like(name: &str) -> Option<&'static str> {
    match name.to_ascii_lowercase().as_str() {
        "int" | "number" | "num" | "integer" => Some("Integer"),
        "string" | "str" | "text" => Some("Text"),
        "bool" | "boolean" => Some("Boolean"),
        _ => None,
    }
}
