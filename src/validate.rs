use std::collections::HashMap;

use crate::ast::{
    BinaryOperator, BindingKind, Branch, Expression, ExpressionKind, Function, ItemType, KeyType,
    ListEnd, Name, Stage, Statement, Update, ValueType,
};
use crate::{Diagnostic, Position};

pub(crate) use crate::ast::Type;

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(crate) struct BindingId(pub usize);

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) struct FunctionId(pub usize);

pub(crate) struct TypedExpression {
    pub value: Value,
    pub kind: Type,
    pub position: Position,
}

pub(crate) enum Value {
    Text(String),
    Integer(i64),
    Boolean(bool),
    Binding(BindingId),
    List(Vec<TypedExpression>),
    ListLength(Box<TypedExpression>),
    ListItem {
        index: Box<TypedExpression>,
        source: Box<TypedExpression>,
    },
    EndItem {
        end: ListEnd,
        source: Box<TypedExpression>,
    },
    Append {
        source: Box<TypedExpression>,
        value: Box<TypedExpression>,
    },
    RemoveEnd {
        source: Box<TypedExpression>,
        end: ListEnd,
    },
    Dictionary(Vec<(TypedExpression, TypedExpression)>),
    Lookup {
        key: Box<TypedExpression>,
        source: Box<TypedExpression>,
        fallback: Box<TypedExpression>,
    },
    HasKey {
        source: Box<TypedExpression>,
        key: Box<TypedExpression>,
    },
    Update {
        source: Box<TypedExpression>,
        key: Box<TypedExpression>,
        operation: Update<TypedExpression>,
    },
    Negate(Box<TypedExpression>),
    Not(Box<TypedExpression>),
    Binary {
        left: Box<TypedExpression>,
        operator: BinaryOperator,
        right: Box<TypedExpression>,
    },
    Call {
        function: FunctionId,
        arguments: Vec<TypedExpression>,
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
    If {
        branches: Vec<ValidatedBranch>,
        else_body: Option<Vec<ValidatedStatement>>,
    },
    While {
        condition: TypedExpression,
        body: Vec<ValidatedStatement>,
    },
    Repeat {
        count: TypedExpression,
        body: Vec<ValidatedStatement>,
    },
    ForEach {
        item: BindingId,
        value: Option<BindingId>,
        source: TypedExpression,
        body: Vec<ValidatedStatement>,
    },
    Return(TypedExpression),
}

pub(crate) struct ValidatedBranch {
    pub condition: TypedExpression,
    pub body: Vec<ValidatedStatement>,
}

pub(crate) struct ValidatedFunction {
    pub id: FunctionId,
    pub parameters: Vec<(BindingId, Type)>,
    pub result: Type,
    pub body: Vec<ValidatedStatement>,
}

pub(crate) struct ValidatedProgram {
    pub functions: Vec<ValidatedFunction>,
    pub statements: Vec<ValidatedStatement>,
}

#[derive(Clone, Copy)]
struct Binding {
    id: BindingId,
    mutability: BindingKind,
    kind: Type,
}

struct Signature {
    id: FunctionId,
    parameters: Vec<Type>,
    result: Type,
}

struct Validator {
    functions: HashMap<String, Signature>,
    scopes: Vec<HashMap<String, Binding>>,
    result: Option<Type>,
    next_id: usize,
}

fn require_type(value: &TypedExpression, expected: Type) -> Result<(), Diagnostic> {
    if expected == Type::List(ItemType::Text)
        && matches!(&value.value, Value::List(items) if items.is_empty())
        && value.kind != expected
    {
        return Err(Diagnostic::syntax(
            value.position,
            format!(
                "expected text list, found {}; write 'empty List of Text' for an empty text list",
                value.kind.label()
            ),
        ));
    }
    if value.kind != expected {
        return Err(Diagnostic::TypeMismatch {
            position: value.position,
            expected: expected.label(),
            found: value.kind.label(),
        });
    }
    Ok(())
}

fn list_item_type(source: &TypedExpression) -> Result<ItemType, Diagnostic> {
    match source.kind {
        Type::List(item) => Ok(item),
        Type::Text | Type::Integer | Type::Boolean | Type::Dictionary(..) => {
            Err(Diagnostic::TypeMismatch {
                position: source.position,
                expected: Type::List(ItemType::Integer).label(),
                found: source.kind.label(),
            })
        }
    }
}

fn dictionary_types(source: &TypedExpression) -> Result<(Type, Type), Diagnostic> {
    let Type::Dictionary(key, value) = source.kind else {
        return Err(Diagnostic::syntax(
            source.position,
            format!("expected dictionary, found {}", source.kind.label()),
        ));
    };
    Ok((key.kind(), value.kind()))
}

#[derive(Eq, Hash, PartialEq)]
enum LiteralKey<'a> {
    Integer(i64),
    Text(&'a str),
}

fn check_duplicate_keys(entries: &[(TypedExpression, TypedExpression)]) -> Result<(), Diagnostic> {
    let mut seen = HashMap::new();
    for (key, _) in entries {
        let literal = match &key.value {
            Value::Text(text) => LiteralKey::Text(text),
            Value::Integer(n) => LiteralKey::Integer(*n),
            Value::Negate(operand) => {
                let Value::Integer(n) = operand.value else {
                    continue;
                };
                let Some(n) = n.checked_neg() else { continue };
                LiteralKey::Integer(n)
            }
            Value::Binding(_)
            | Value::Binary { .. }
            | Value::Call { .. }
            | Value::Lookup { .. }
            | Value::List(_)
            | Value::ListLength(_)
            | Value::ListItem { .. }
            | Value::EndItem { .. }
            | Value::Append { .. }
            | Value::RemoveEnd { .. }
            | Value::Boolean(_)
            | Value::Dictionary(_)
            | Value::Update { .. }
            | Value::HasKey { .. }
            | Value::Not(_)
            | Value::Collection { .. } => continue,
        };
        if let Some(first) = seen.insert(literal, key.position) {
            return Err(Diagnostic::syntax(
                key.position,
                format!(
                    "duplicate dictionary key, first declared at {}:{}",
                    first.line, first.column
                ),
            ));
        }
    }
    Ok(())
}

fn always_returns(statements: &[ValidatedStatement]) -> bool {
    statements.iter().any(|statement| match statement {
        ValidatedStatement::Return(_) => true,
        ValidatedStatement::If {
            branches,
            else_body,
        } => {
            else_body.as_deref().is_some_and(always_returns)
                && branches.iter().all(|branch| always_returns(&branch.body))
        }
        ValidatedStatement::Declare { .. }
        | ValidatedStatement::Set { .. }
        | ValidatedStatement::Show(_)
        | ValidatedStatement::While { .. }
        | ValidatedStatement::Repeat { .. }
        | ValidatedStatement::ForEach { .. } => false,
    })
}

impl Validator {
    fn allocate_id(&mut self) -> BindingId {
        let id = BindingId(self.next_id);
        self.next_id += 1;
        id
    }

    fn lookup(&self, name: &Name) -> Result<Binding, Diagnostic> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(&name.text).copied())
            .ok_or_else(|| Diagnostic::UnknownName {
                position: name.position,
                name: name.text.clone(),
            })
    }

    fn require_available(&self, name: &Name) -> Result<(), Diagnostic> {
        if self.functions.contains_key(&name.text)
            || self
                .scopes
                .iter()
                .any(|scope| scope.contains_key(&name.text))
        {
            return Err(Diagnostic::DuplicateName {
                position: name.position,
                name: name.text.clone(),
            });
        }
        Ok(())
    }

    fn declare(
        &mut self,
        name: Name,
        mutability: BindingKind,
        kind: Type,
    ) -> Result<BindingId, Diagnostic> {
        self.require_available(&name)?;
        let id = self.allocate_id();
        let binding = Binding {
            id,
            mutability,
            kind,
        };
        self.scopes
            .last_mut()
            .expect("validation always has an open scope")
            .insert(name.text, binding);
        Ok(id)
    }

    fn scoped<T>(
        &mut self,
        scope: HashMap<String, Binding>,
        action: impl FnOnce(&mut Self) -> Result<T, Diagnostic>,
    ) -> Result<T, Diagnostic> {
        self.scopes.push(scope);
        let result = action(self);
        self.scopes.pop();
        result
    }

    fn dictionary(
        &mut self,
        entries: Vec<(Expression, Expression)>,
    ) -> Result<(Value, Type), Diagnostic> {
        let mut typed = Vec::with_capacity(entries.len());
        let mut entries = entries.into_iter();
        let (key, value) = entries
            .next()
            .expect("untyped dictionary literals contain at least one entry");
        let key = self.expression(key)?;
        let key_type = match key.kind {
            Type::Text => KeyType::Text,
            Type::Integer => KeyType::Integer,
            Type::List(_) | Type::Boolean | Type::Dictionary(..) => {
                return Err(Diagnostic::syntax(
                    key.position,
                    "dictionary keys must be Text or Integer",
                ));
            }
        };
        let value = self.expression(value)?;
        let value_type = match value.kind {
            Type::Text => ValueType::Text,
            Type::Integer => ValueType::Integer,
            Type::Boolean => ValueType::Boolean,
            Type::List(item) => ValueType::List(item),
            Type::Dictionary(..) => {
                return Err(Diagnostic::syntax(
                    value.position,
                    "nested dictionaries are not supported",
                ));
            }
        };
        typed.push((key, value));
        for (key, value) in entries {
            let key = self.expression(key)?;
            require_type(&key, key_type.kind())?;
            let value = self.expression(value)?;
            require_type(&value, value_type.kind())?;
            typed.push((key, value));
        }
        check_duplicate_keys(&typed)?;
        Ok((
            Value::Dictionary(typed),
            Type::Dictionary(key_type, value_type),
        ))
    }

    fn dictionary_update(
        &mut self,
        source: Expression,
        key: Expression,
        operation: Update<Expression>,
    ) -> Result<(Value, Type), Diagnostic> {
        let source = Box::new(self.expression(source)?);
        let kind = source.kind;
        let (key_type, value_type) = dictionary_types(&source)?;
        let key = self.checked_operand(key, key_type)?;
        let operation = match operation {
            Update::Add(value) => Update::Add(self.checked_operand(*value, value_type)?),
            Update::Change(value) => Update::Change(self.checked_operand(*value, value_type)?),
            Update::Remove => Update::Remove,
        };
        Ok((
            Value::Update {
                source,
                key,
                operation,
            },
            kind,
        ))
    }

    fn dictionary_lookup(
        &mut self,
        key: Expression,
        source: Expression,
        fallback: Expression,
    ) -> Result<(Value, Type), Diagnostic> {
        let key = Box::new(self.expression(key)?);
        let source = Box::new(self.expression(source)?);
        let (key_type, value_type) = dictionary_types(&source)?;
        require_type(&key, key_type)?;
        let fallback = self.checked_operand(fallback, value_type)?;
        Ok((
            Value::Lookup {
                key,
                source,
                fallback,
            },
            value_type,
        ))
    }

    fn list_operand(
        &mut self,
        source: Expression,
    ) -> Result<(Box<TypedExpression>, ItemType), Diagnostic> {
        let source = self.expression(source)?;
        let item = list_item_type(&source)?;
        Ok((Box::new(source), item))
    }

    fn list(&mut self, items: Vec<Expression>) -> Result<(Value, Type), Diagnostic> {
        let mut values = Vec::with_capacity(items.len());
        let mut item_type = ItemType::Integer;
        for (index, item) in items.into_iter().enumerate() {
            let value = self.expression(item)?;
            if index == 0 && value.kind == Type::Text {
                item_type = ItemType::Text;
            }
            require_type(&value, item_type.kind())?;
            values.push(value);
        }
        Ok((Value::List(values), Type::List(item_type)))
    }

    fn list_length(&mut self, source: Expression) -> Result<(Value, Type), Diagnostic> {
        let (source, _) = self.list_operand(source)?;
        Ok((Value::ListLength(source), Type::Integer))
    }

    fn list_item(
        &mut self,
        index: Expression,
        source: Expression,
    ) -> Result<(Value, Type), Diagnostic> {
        let index = self.checked_operand(index, Type::Integer)?;
        let (source, item) = self.list_operand(source)?;
        Ok((Value::ListItem { index, source }, item.kind()))
    }

    fn end_item(&mut self, end: ListEnd, source: Expression) -> Result<(Value, Type), Diagnostic> {
        let (source, item) = self.list_operand(source)?;
        Ok((Value::EndItem { end, source }, item.kind()))
    }

    fn list_append(
        &mut self,
        source: Expression,
        value: Expression,
        position: Position,
    ) -> Result<(Value, Type), Diagnostic> {
        let source = Box::new(self.expression(source)?);
        if let Type::Dictionary(..) = source.kind {
            return Err(Diagnostic::syntax(
                position,
                "expected 'as' after the key being added",
            ));
        }
        let item = list_item_type(&source)?;
        let kind = source.kind;
        let value = self.checked_operand(value, item.kind())?;
        Ok((Value::Append { source, value }, kind))
    }

    fn list_removal(
        &mut self,
        source: Expression,
        end: ListEnd,
    ) -> Result<(Value, Type), Diagnostic> {
        let (source, _) = self.list_operand(source)?;
        let kind = source.kind;
        Ok((Value::RemoveEnd { source, end }, kind))
    }

    fn checked_operand(
        &mut self,
        operand: Expression,
        kind: Type,
    ) -> Result<Box<TypedExpression>, Diagnostic> {
        let operand = self.expression(operand)?;
        require_type(&operand, kind)?;
        Ok(Box::new(operand))
    }

    fn expression(&mut self, expression: Expression) -> Result<TypedExpression, Diagnostic> {
        let position = expression.position;
        let (value, kind) = match expression.kind {
            ExpressionKind::Text(text) => (Value::Text(text), Type::Text),
            ExpressionKind::Integer(number) => (Value::Integer(number), Type::Integer),
            ExpressionKind::Boolean(value) => (Value::Boolean(value), Type::Boolean),
            ExpressionKind::EmptyList(item) => (Value::List(Vec::new()), Type::List(item)),
            ExpressionKind::EmptyDictionary(key, value) => {
                (Value::Dictionary(Vec::new()), Type::Dictionary(key, value))
            }
            ExpressionKind::Dictionary(entries) => self.dictionary(entries)?,
            ExpressionKind::Lookup {
                key,
                source,
                fallback,
            } => self.dictionary_lookup(*key, *source, *fallback)?,
            ExpressionKind::HasKey { source, key } => {
                let source = Box::new(self.expression(*source)?);
                let (key_type, _) = dictionary_types(&source)?;
                let key = self.checked_operand(*key, key_type)?;
                (Value::HasKey { source, key }, Type::Boolean)
            }
            ExpressionKind::Update {
                source,
                key,
                operation,
            } => self.dictionary_update(*source, *key, operation)?,
            ExpressionKind::Name(name) => {
                let binding = self.lookup(&name)?;
                (Value::Binding(binding.id), binding.kind)
            }
            ExpressionKind::List(items) => self.list(items)?,
            ExpressionKind::ListLength(source) => self.list_length(*source)?,
            ExpressionKind::ListItem { index, source } => self.list_item(*index, *source)?,
            ExpressionKind::EndItem { end, source } => self.end_item(end, *source)?,
            ExpressionKind::Append { source, value } => {
                self.list_append(*source, *value, position)?
            }
            ExpressionKind::RemoveEnd { source, end } => self.list_removal(*source, end)?,
            ExpressionKind::Negate(value) => {
                let value = self.expression(*value)?;
                require_type(&value, Type::Integer)?;
                (Value::Negate(Box::new(value)), Type::Integer)
            }
            ExpressionKind::Not(value) => {
                let value = self.expression(*value)?;
                require_type(&value, Type::Boolean)?;
                (Value::Not(Box::new(value)), Type::Boolean)
            }
            ExpressionKind::Binary {
                left,
                operator,
                right,
            } => self.binary(*left, operator, *right, position)?,
            ExpressionKind::Call { name, arguments } => {
                let Some(signature) = self.functions.get(&name.text) else {
                    return Err(Diagnostic::UnknownFunction {
                        position: name.position,
                        name: name.text,
                    });
                };
                let (function, parameters, result) =
                    (signature.id, signature.parameters.clone(), signature.result);
                if arguments.len() != parameters.len() {
                    return Err(Diagnostic::ArgumentCount {
                        position: name.position,
                        name: name.text,
                        expected: parameters.len(),
                        found: arguments.len(),
                    });
                }
                let mut values = Vec::with_capacity(arguments.len());
                for (argument, parameter) in arguments.into_iter().zip(parameters) {
                    let value = self.expression(argument)?;
                    require_type(&value, parameter)?;
                    values.push(value);
                }
                (
                    Value::Call {
                        function,
                        arguments: values,
                    },
                    result,
                )
            }
            ExpressionKind::Collection {
                item,
                source,
                stages,
            } => self.collection(item, *source, stages)?,
        };
        Ok(TypedExpression {
            value,
            kind,
            position,
        })
    }

    fn binary(
        &mut self,
        left: Expression,
        operator: BinaryOperator,
        right: Expression,
        position: Position,
    ) -> Result<(Value, Type), Diagnostic> {
        let (operand, result) = match operator {
            BinaryOperator::Equal | BinaryOperator::NotEqual => {
                return self.equality(left, operator, right, position);
            }
            BinaryOperator::Add
            | BinaryOperator::Subtract
            | BinaryOperator::Multiply
            | BinaryOperator::Divide
            | BinaryOperator::Remainder => (Type::Integer, Type::Integer),
            BinaryOperator::Less
            | BinaryOperator::LessEqual
            | BinaryOperator::Greater
            | BinaryOperator::GreaterEqual => (Type::Integer, Type::Boolean),
            BinaryOperator::And | BinaryOperator::Or => (Type::Boolean, Type::Boolean),
        };
        let left = self.checked_operand(left, operand)?;
        let right = self.checked_operand(right, operand)?;
        Ok((
            Value::Binary {
                left,
                operator,
                right,
            },
            result,
        ))
    }

    fn equality(
        &mut self,
        left: Expression,
        operator: BinaryOperator,
        right: Expression,
        position: Position,
    ) -> Result<(Value, Type), Diagnostic> {
        let left = Box::new(self.expression(left)?);
        let right = Box::new(self.expression(right)?);
        let comparable = |kind: Type| matches!(kind, Type::Integer | Type::Text | Type::Boolean);
        if !comparable(left.kind) || !comparable(right.kind) {
            return Err(Diagnostic::syntax(
                position,
                format!(
                    "cannot compare {} with {}; 'is' compares integers, text, or Booleans",
                    left.kind.label(),
                    right.kind.label()
                ),
            ));
        }
        if left.kind != right.kind {
            return Err(Diagnostic::syntax(
                position,
                format!(
                    "cannot compare {} with {}",
                    left.kind.label(),
                    right.kind.label()
                ),
            ));
        }
        Ok((
            Value::Binary {
                left,
                operator,
                right,
            },
            Type::Boolean,
        ))
    }

    fn collection(
        &mut self,
        item: Name,
        source: Expression,
        stages: Vec<Stage>,
    ) -> Result<(Value, Type), Diagnostic> {
        let source = self.expression(source)?;
        require_type(&source, Type::List(ItemType::Integer))?;
        self.require_available(&item)?;
        let id = self.allocate_id();
        let item_binding = Binding {
            id,
            mutability: BindingKind::Fixed,
            kind: Type::Integer,
        };
        let mut typed_stages = Vec::with_capacity(stages.len());
        for stage in stages {
            let item_scope = HashMap::from([(item.text.clone(), item_binding)]);
            let typed = match stage {
                Stage::Keep(expression) => {
                    let value = self.scoped(item_scope, |this| this.expression(expression))?;
                    require_type(&value, Type::Boolean)?;
                    TypedStage::Keep(value)
                }
                Stage::Transform(expression) => {
                    let value = self.scoped(item_scope, |this| this.expression(expression))?;
                    require_type(&value, Type::Integer)?;
                    TypedStage::Transform(value)
                }
                Stage::Take { count, position } => {
                    let count = self.expression(count)?;
                    require_type(&count, Type::Integer)?;
                    TypedStage::Take { count, position }
                }
                Stage::Sort => TypedStage::Sort,
            };
            typed_stages.push(typed);
        }
        Ok((
            Value::Collection {
                item: id,
                source: Box::new(source),
                stages: typed_stages,
            },
            Type::List(ItemType::Integer),
        ))
    }

    fn condition(&mut self, condition: Expression) -> Result<TypedExpression, Diagnostic> {
        let condition = self.expression(condition)?;
        require_type(&condition, Type::Boolean)?;
        Ok(condition)
    }

    fn block(&mut self, statements: Vec<Statement>) -> Result<Vec<ValidatedStatement>, Diagnostic> {
        self.scoped(HashMap::new(), |this| this.statements(statements))
    }

    fn statements(
        &mut self,
        statements: Vec<Statement>,
    ) -> Result<Vec<ValidatedStatement>, Diagnostic> {
        statements
            .into_iter()
            .map(|statement| self.statement(statement))
            .collect()
    }

    fn statement(&mut self, statement: Statement) -> Result<ValidatedStatement, Diagnostic> {
        match statement {
            Statement::Declare { kind, name, value } => {
                self.require_available(&name)?;
                let value = self.expression(value)?;
                let id = self.declare(name, kind, value.kind)?;
                Ok(ValidatedStatement::Declare { id, value })
            }
            Statement::Set { name, value } => {
                let binding = self.lookup(&name)?;
                match binding.mutability {
                    BindingKind::Fixed => Err(Diagnostic::ImmutableBinding {
                        position: name.position,
                        name: name.text,
                    }),
                    BindingKind::Variable => {
                        let value = self.expression(value)?;
                        require_type(&value, binding.kind)?;
                        Ok(ValidatedStatement::Set {
                            id: binding.id,
                            value,
                        })
                    }
                }
            }
            Statement::Show(value) => Ok(ValidatedStatement::Show(self.expression(value)?)),
            Statement::If {
                branches,
                else_body,
            } => {
                let mut validated = Vec::with_capacity(branches.len());
                for Branch { condition, body } in branches {
                    validated.push(ValidatedBranch {
                        condition: self.condition(condition)?,
                        body: self.block(body)?,
                    });
                }
                let else_body = else_body.map(|body| self.block(body)).transpose()?;
                Ok(ValidatedStatement::If {
                    branches: validated,
                    else_body,
                })
            }
            Statement::While { condition, body } => Ok(ValidatedStatement::While {
                condition: self.condition(condition)?,
                body: self.block(body)?,
            }),
            Statement::Repeat { count, body } => {
                let count = self.expression(count)?;
                require_type(&count, Type::Integer)?;
                Ok(ValidatedStatement::Repeat {
                    count,
                    body: self.block(body)?,
                })
            }
            Statement::ForEach {
                item,
                value,
                source,
                body,
            } => {
                let source = self.expression(source)?;
                self.scoped(HashMap::new(), |this| {
                    let (item, value) = if let Some(value) = value {
                        let (key_type, value_type) = dictionary_types(&source)?;
                        (
                            this.declare(item, BindingKind::Fixed, key_type)?,
                            Some(this.declare(value, BindingKind::Fixed, value_type)?),
                        )
                    } else {
                        let item_type = list_item_type(&source)?;
                        (
                            this.declare(item, BindingKind::Fixed, item_type.kind())?,
                            None,
                        )
                    };
                    Ok(ValidatedStatement::ForEach {
                        item,
                        value,
                        source,
                        body: this.statements(body)?,
                    })
                })
            }
            Statement::Return(value) => {
                let value = self.expression(value)?;
                let Some(result) = self.result else {
                    return Err(Diagnostic::syntax(
                        value.position,
                        "return is only allowed inside a function",
                    ));
                };
                require_type(&value, result)?;
                Ok(ValidatedStatement::Return(value))
            }
            Statement::Function(function) => Err(Diagnostic::syntax(
                function.name.position,
                "functions can only be declared at top level",
            )),
        }
    }

    fn function(&mut self, function: Function) -> Result<ValidatedFunction, Diagnostic> {
        let id = self
            .functions
            .get(&function.name.text)
            .map(|signature| signature.id)
            .expect("function signatures are collected before bodies are validated");
        let outer_scopes = std::mem::replace(&mut self.scopes, vec![HashMap::new()]);
        self.result = Some(function.result);
        let validated = self.function_body(function, id);
        self.result = None;
        self.scopes = outer_scopes;
        validated
    }

    fn function_body(
        &mut self,
        function: Function,
        id: FunctionId,
    ) -> Result<ValidatedFunction, Diagnostic> {
        let mut parameters = Vec::with_capacity(function.parameters.len());
        for parameter in function.parameters {
            let kind = parameter.kind;
            parameters.push((
                self.declare(parameter.name, BindingKind::Fixed, kind)?,
                kind,
            ));
        }
        let body = self.statements(function.body)?;
        if !always_returns(&body) {
            return Err(Diagnostic::MissingReturn {
                position: function.name.position,
                name: function.name.text,
            });
        }
        Ok(ValidatedFunction {
            id,
            parameters,
            result: function.result,
            body,
        })
    }
}

pub(crate) fn validate(statements: Vec<Statement>) -> Result<ValidatedProgram, Diagnostic> {
    let mut functions = HashMap::new();
    for statement in &statements {
        if let Statement::Function(function) = statement {
            if functions.contains_key(&function.name.text) {
                return Err(Diagnostic::DuplicateName {
                    position: function.name.position,
                    name: function.name.text.clone(),
                });
            }
            let signature = Signature {
                id: FunctionId(functions.len()),
                parameters: function
                    .parameters
                    .iter()
                    .map(|parameter| parameter.kind)
                    .collect(),
                result: function.result,
            };
            functions.insert(function.name.text.clone(), signature);
        }
    }
    let mut validator = Validator {
        functions,
        scopes: vec![HashMap::new()],
        result: None,
        next_id: 0,
    };
    let mut program = ValidatedProgram {
        functions: Vec::new(),
        statements: Vec::new(),
    };
    for statement in statements {
        match statement {
            Statement::Function(function) => {
                program.functions.push(validator.function(function)?);
            }
            statement => program.statements.push(validator.statement(statement)?),
        }
    }
    Ok(program)
}
