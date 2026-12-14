use std::collections::HashMap;

use crate::Diagnostic;
use crate::ast::{BindingKind, Expression, Statement};

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(crate) struct BindingId(pub usize);

pub(crate) enum Value {
    Text(String),
    Binding(BindingId),
}

pub(crate) enum ValidatedStatement {
    Declare { id: BindingId, value: Value },
    Set { id: BindingId, value: Value },
    Show(Value),
}

fn resolve(
    expression: Expression,
    symbols: &HashMap<String, (BindingId, BindingKind)>,
) -> Result<Value, Diagnostic> {
    match expression {
        Expression::Text(value) => Ok(Value::Text(value)),
        Expression::Name(name) => symbols
            .get(&name.text)
            .map(|(id, _)| Value::Binding(*id))
            .ok_or(Diagnostic::UnknownName {
                position: name.position,
                name: name.text,
            }),
    }
}

pub(crate) fn validate(statements: Vec<Statement>) -> Result<Vec<ValidatedStatement>, Diagnostic> {
    let mut symbols = HashMap::new();
    let mut validated = Vec::new();
    for statement in statements {
        match statement {
            Statement::Declare { kind, name, value } => {
                if symbols.contains_key(&name.text) {
                    return Err(Diagnostic::DuplicateName {
                        position: name.position,
                        name: name.text,
                    });
                }
                let value = resolve(value, &symbols)?;
                let id = BindingId(symbols.len());
                symbols.insert(name.text, (id, kind));
                validated.push(ValidatedStatement::Declare { id, value });
            }
            Statement::Set { name, value } => {
                let Some((id, kind)) = symbols.get(&name.text).copied() else {
                    return Err(Diagnostic::UnknownName {
                        position: name.position,
                        name: name.text,
                    });
                };
                match kind {
                    BindingKind::Fixed => {
                        return Err(Diagnostic::ImmutableBinding {
                            position: name.position,
                            name: name.text,
                        });
                    }
                    BindingKind::Variable => validated.push(ValidatedStatement::Set {
                        id,
                        value: resolve(value, &symbols)?,
                    }),
                }
            }
            Statement::Show(value) => {
                validated.push(ValidatedStatement::Show(resolve(value, &symbols)?))
            }
        }
    }
    Ok(validated)
}
