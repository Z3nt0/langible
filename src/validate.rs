use std::collections::HashMap;

use crate::ast::{BinaryOperator, BindingKind, Expression, ExpressionKind, Name, Stage, Statement};
use crate::{Diagnostic, Position};

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(crate) struct BindingId(pub usize);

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

pub(crate) struct TypedExpression {
    pub value: Value,
    pub kind: Type,
    pub position: Position,
}

pub(crate) enum Value {
    Text(String),
    Integer(i64),
    Binding(BindingId),
    List(Vec<TypedExpression>),
    Negate(Box<TypedExpression>),
    Binary {
        left: Box<TypedExpression>,
        operator: BinaryOperator,
        right: Box<TypedExpression>,
    },
    Collection {
        item: BindingId,
        source: Box<TypedExpression>,
        stages: Vec<TypedStage>,
    },
}

pub(crate) enum TypedStage {
    Keep(TypedExpression),
    Transform(TypedExpression),
    Take {
        count: TypedExpression,
        position: Position,
    },
    Sort,
}

pub(crate) enum ValidatedStatement {
    Declare {
        id: BindingId,
        value: TypedExpression,
    },
    Set {
        id: BindingId,
        value: TypedExpression,
    },
    Show(TypedExpression),
}

#[derive(Clone, Copy)]
struct Binding {
    id: BindingId,
    mutability: BindingKind,
    kind: Type,
}

#[derive(Clone, Copy)]
struct LocalBinding<'a> {
    name: &'a str,
    binding: Binding,
}

struct Validator {
    globals: HashMap<String, Binding>,
    next_id: usize,
}

fn require_type(value: &TypedExpression, expected: Type) -> Result<(), Diagnostic> {
    if value.kind != expected {
        return Err(Diagnostic::TypeMismatch {
            position: value.position,
            expected: expected.label(),
            found: value.kind.label(),
        });
    }
    Ok(())
}

impl Validator {
    fn allocate_id(&mut self) -> BindingId {
        let id = BindingId(self.next_id);
        self.next_id += 1;
        id
    }

    fn lookup(&self, name: &Name, locals: &[LocalBinding<'_>]) -> Result<Binding, Diagnostic> {
        locals
            .iter()
            .rev()
            .find(|local| local.name == name.text)
            .map(|local| local.binding)
            .or_else(|| self.globals.get(&name.text).copied())
            .ok_or_else(|| Diagnostic::UnknownName {
                position: name.position,
                name: name.text.clone(),
            })
    }

    fn expression(
        &mut self,
        expression: Expression,
        locals: &[LocalBinding<'_>],
    ) -> Result<TypedExpression, Diagnostic> {
        let position = expression.position;
        let (value, kind) = match expression.kind {
            ExpressionKind::Text(text) => (Value::Text(text), Type::Text),
            ExpressionKind::Integer(number) => (Value::Integer(number), Type::Integer),
            ExpressionKind::Name(name) => {
                let binding = self.lookup(&name, locals)?;
                (Value::Binding(binding.id), binding.kind)
            }
            ExpressionKind::List(items) => {
                let mut values = Vec::with_capacity(items.len());
                for item in items {
                    let value = self.expression(item, locals)?;
                    require_type(&value, Type::Integer)?;
                    values.push(value);
                }
                (Value::List(values), Type::IntegerList)
            }
            ExpressionKind::Negate(value) => {
                let value = self.expression(*value, locals)?;
                require_type(&value, Type::Integer)?;
                (Value::Negate(Box::new(value)), Type::Integer)
            }
            ExpressionKind::Binary {
                left,
                operator,
                right,
            } => {
                let left = self.expression(*left, locals)?;
                require_type(&left, Type::Integer)?;
                let right = self.expression(*right, locals)?;
                require_type(&right, Type::Integer)?;
                let kind = match operator {
                    BinaryOperator::Add
                    | BinaryOperator::Subtract
                    | BinaryOperator::Multiply
                    | BinaryOperator::Divide
                    | BinaryOperator::Remainder => Type::Integer,
                    BinaryOperator::Equal
                    | BinaryOperator::NotEqual
                    | BinaryOperator::Less
                    | BinaryOperator::LessEqual
                    | BinaryOperator::Greater
                    | BinaryOperator::GreaterEqual => Type::Boolean,
                };
                (
                    Value::Binary {
                        left: Box::new(left),
                        operator,
                        right: Box::new(right),
                    },
                    kind,
                )
            }
            ExpressionKind::Collection {
                item,
                source,
                stages,
            } => {
                let source = self.expression(*source, locals)?;
                require_type(&source, Type::IntegerList)?;
                if self.globals.contains_key(&item.text)
                    || locals.iter().any(|local| local.name == item.text)
                {
                    return Err(Diagnostic::DuplicateName {
                        position: item.position,
                        name: item.text,
                    });
                }
                let id = self.allocate_id();
                let mut item_scope = locals.to_vec();
                item_scope.push(LocalBinding {
                    name: &item.text,
                    binding: Binding {
                        id,
                        mutability: BindingKind::Fixed,
                        kind: Type::Integer,
                    },
                });
                let mut typed_stages = Vec::with_capacity(stages.len());
                for stage in stages {
                    let typed = match stage {
                        Stage::Keep(expression) => {
                            let value = self.expression(expression, &item_scope)?;
                            require_type(&value, Type::Boolean)?;
                            TypedStage::Keep(value)
                        }
                        Stage::Transform(expression) => {
                            let value = self.expression(expression, &item_scope)?;
                            require_type(&value, Type::Integer)?;
                            TypedStage::Transform(value)
                        }
                        Stage::Take { count, position } => {
                            let count = self.expression(count, locals)?;
                            require_type(&count, Type::Integer)?;
                            TypedStage::Take { count, position }
                        }
                        Stage::Sort => TypedStage::Sort,
                    };
                    typed_stages.push(typed);
                }
                (
                    Value::Collection {
                        item: id,
                        source: Box::new(source),
                        stages: typed_stages,
                    },
                    Type::IntegerList,
                )
            }
        };
        Ok(TypedExpression {
            value,
            kind,
            position,
        })
    }

    fn statement(&mut self, statement: Statement) -> Result<ValidatedStatement, Diagnostic> {
        match statement {
            Statement::Declare { kind, name, value } => {
                if self.globals.contains_key(&name.text) {
                    return Err(Diagnostic::DuplicateName {
                        position: name.position,
                        name: name.text,
                    });
                }
                let value = self.expression(value, &[])?;
                let id = self.allocate_id();
                self.globals.insert(
                    name.text,
                    Binding {
                        id,
                        mutability: kind,
                        kind: value.kind,
                    },
                );
                Ok(ValidatedStatement::Declare { id, value })
            }
            Statement::Set { name, value } => {
                let binding = self.lookup(&name, &[])?;
                match binding.mutability {
                    BindingKind::Fixed => Err(Diagnostic::ImmutableBinding {
                        position: name.position,
                        name: name.text,
                    }),
                    BindingKind::Variable => {
                        let value = self.expression(value, &[])?;
                        require_type(&value, binding.kind)?;
                        Ok(ValidatedStatement::Set {
                            id: binding.id,
                            value,
                        })
                    }
                }
            }
            Statement::Show(value) => Ok(ValidatedStatement::Show(self.expression(value, &[])?)),
        }
    }
}

pub(crate) fn validate(statements: Vec<Statement>) -> Result<Vec<ValidatedStatement>, Diagnostic> {
    let mut validator = Validator {
        globals: HashMap::new(),
        next_id: 0,
    };
    statements
        .into_iter()
        .map(|statement| validator.statement(statement))
        .collect()
}
