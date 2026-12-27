use std::collections::{HashMap, HashSet};

use crate::ast::{
    BinaryOperator, BindingKind, Branch, Expression, ExpressionKind, FieldUpdate, Function, Input,
    ItemType, KeyType, ListEnd, Name, Program, Record, RecordId, Stage, Statement, Update,
    ValueType,
};
use crate::{Diagnostic, Position};

pub(crate) use crate::ast::Type;

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(crate) struct BindingId(pub usize);

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) struct FunctionId(pub usize);

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) struct FieldId(pub usize);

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
    Record(Vec<(FieldId, TypedExpression)>),
    Field {
        source: Box<TypedExpression>,
        field: FieldId,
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
    ReadArgument {
        id: BindingId,
        index: usize,
        kind: ItemType,
    },
    ReadFile {
        id: BindingId,
        path: Box<TypedExpression>,
        position: Position,
    },
    Declare {
        id: BindingId,
        value: TypedExpression,
    },
    Set {
        id: BindingId,
        value: TypedExpression,
    },
    SetField {
        id: BindingId,
        field: FieldId,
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

pub(crate) struct Argument {
    pub number: i64,
    pub name: String,
    pub position: Position,
}

pub(crate) struct ValidatedProgram {
    pub records: Vec<Record>,
    pub arguments: Vec<Argument>,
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
    records: Vec<Record>,
    record_ids: HashMap<String, RecordId>,
    arguments: Vec<Argument>,
    functions: HashMap<String, Signature>,
    scopes: Vec<HashMap<String, Binding>>,
    result: Option<Type>,
    next_id: usize,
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
            | Value::Record(_)
            | Value::Field { .. }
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
        ValidatedStatement::ReadArgument { .. }
        | ValidatedStatement::ReadFile { .. }
        | ValidatedStatement::Declare { .. }
        | ValidatedStatement::Set { .. }
        | ValidatedStatement::SetField { .. }
        | ValidatedStatement::Show(_)
        | ValidatedStatement::While { .. }
        | ValidatedStatement::Repeat { .. }
        | ValidatedStatement::ForEach { .. } => false,
    })
}

impl Validator {
    fn record(&self, RecordId(id): RecordId) -> &Record {
        &self.records[id as usize]
    }

    fn spelling(&self, kind: Type) -> String {
        match kind {
            Type::Text => String::from("Text"),
            Type::Integer => String::from("Integer"),
            Type::Boolean => String::from("Boolean"),
            Type::List(item) => format!("List of {}", self.spelling(item.kind())),
            Type::Dictionary(key, value) => format!(
                "Dictionary of {} to {}",
                self.spelling(key.kind()),
                self.spelling(value.kind())
            ),
            Type::Record(id) => self.record(id).name.text.clone(),
        }
    }

    fn label(&self, kind: Type) -> String {
        match kind {
            Type::Text => String::from("text"),
            Type::Integer => String::from("integer"),
            Type::Boolean => String::from("boolean"),
            Type::List(ItemType::Integer) => String::from("integer list"),
            Type::List(ItemType::Text) => String::from("text list"),
            Type::List(ItemType::Record(_)) | Type::Dictionary(..) | Type::Record(_) => {
                self.spelling(kind)
            }
        }
    }

    fn type_mismatch(&self, value: &TypedExpression, expected: Type) -> Diagnostic {
        let expected_label = self.label(expected);
        let found = self.label(value.kind);
        if matches!(&value.value, Value::List(items) if items.is_empty()) {
            let hint = match expected {
                Type::List(ItemType::Text) => Some("an empty text list"),
                Type::List(ItemType::Record(_)) => Some("an empty list"),
                Type::List(ItemType::Integer)
                | Type::Text
                | Type::Integer
                | Type::Boolean
                | Type::Dictionary(..)
                | Type::Record(_) => None,
            };
            if let Some(hint) = hint {
                return Diagnostic::syntax(
                    value.position,
                    format!(
                        "expected {expected_label}, found {found}; write 'empty {}' for {hint}",
                        self.spelling(expected)
                    ),
                );
            }
        }
        Diagnostic::TypeMismatch {
            position: value.position,
            expected: expected_label.into(),
            found: found.into(),
        }
    }

    fn require_type(&self, value: &TypedExpression, expected: Type) -> Result<(), Diagnostic> {
        if value.kind != expected {
            return Err(self.type_mismatch(value, expected));
        }
        Ok(())
    }

    fn list_item_type(&self, source: &TypedExpression) -> Result<ItemType, Diagnostic> {
        match source.kind {
            Type::List(item) => Ok(item),
            Type::Text | Type::Integer | Type::Boolean | Type::Dictionary(..) | Type::Record(_) => {
                Err(self.type_mismatch(source, Type::List(ItemType::Integer)))
            }
        }
    }

    fn dictionary_types(&self, source: &TypedExpression) -> Result<(Type, Type), Diagnostic> {
        let Type::Dictionary(key, value) = source.kind else {
            return Err(Diagnostic::syntax(
                source.position,
                format!("expected dictionary, found {}", self.label(source.kind)),
            ));
        };
        Ok((key.kind(), value.kind()))
    }

    fn field_of(
        &self,
        kind: Type,
        position: Position,
        field: &Name,
    ) -> Result<(FieldId, Type), Diagnostic> {
        let Type::Record(id) = kind else {
            return Err(Diagnostic::syntax(
                position,
                format!("expected a record, found {}", self.label(kind)),
            ));
        };
        let record = self.record(id);
        record
            .fields
            .iter()
            .position(|declared| declared.name.text == field.text)
            .map(|index| (FieldId(index), record.fields[index].kind))
            .ok_or_else(|| {
                let fields: Vec<_> = record
                    .fields
                    .iter()
                    .map(|declared| declared.name.text.as_str())
                    .collect();
                Diagnostic::syntax(
                    field.position,
                    format!(
                        "'{}' has no field '{}'; its fields are: {}",
                        record.name.text,
                        field.text,
                        fields.join(", ")
                    ),
                )
            })
    }

    fn record_value(
        &mut self,
        id: RecordId,
        values: Vec<(Name, Expression)>,
        position: Position,
    ) -> Result<(Value, Type), Diagnostic> {
        let kind = Type::Record(id);
        let mut typed = Vec::with_capacity(values.len());
        let mut given = vec![false; self.record(id).fields.len()];
        for (name, value) in values {
            let (field, field_type) = self.field_of(kind, position, &name)?;
            if std::mem::replace(&mut given[field.0], true) {
                return Err(Diagnostic::syntax(
                    name.position,
                    format!("field '{}' already has a value", name.text),
                ));
            }
            let value = self.expression(value)?;
            self.require_type(&value, field_type)?;
            typed.push((field, value));
        }
        if let Some(missing) = given.iter().position(|given| !given) {
            let record = self.record(id);
            return Err(Diagnostic::syntax(
                position,
                format!(
                    "'{}' needs a value for '{}'",
                    record.name.text, record.fields[missing].name.text
                ),
            ));
        }
        Ok((Value::Record(typed), kind))
    }

    fn field_read(&mut self, name: Name, source: Expression) -> Result<(Value, Type), Diagnostic> {
        let source = Box::new(self.expression(source)?);
        let (field, kind) = self.field_of(source.kind, source.position, &name)?;
        Ok((Value::Field { source, field }, kind))
    }

    fn unknown_function(&self, name: Name) -> Diagnostic {
        let Some(id) = self.record_ids.get(&name.text) else {
            return Diagnostic::UnknownFunction {
                position: name.position,
                name: name.text,
            };
        };
        Diagnostic::syntax(
            name.position,
            format!(
                "'{0}' is a record; label each value, as in '{0}({1}: ...)'",
                name.text,
                self.record(*id).fields[0].name.text
            ),
        )
    }

    fn update_field(&mut self, update: FieldUpdate) -> Result<ValidatedStatement, Diagnostic> {
        let FieldUpdate {
            field,
            target,
            value,
        } = update;
        let binding = self.updatable(&target)?;
        let (field, kind) = self.field_of(binding.kind, target.position, &field)?;
        let value = self.expression(value)?;
        self.require_type(&value, kind)?;
        Ok(ValidatedStatement::SetField {
            id: binding.id,
            field,
            value,
        })
    }

    fn updatable(&self, name: &Name) -> Result<Binding, Diagnostic> {
        let binding = self.lookup(name)?;
        match binding.mutability {
            BindingKind::Fixed => Err(Diagnostic::ImmutableBinding {
                position: name.position,
                name: name.text.clone(),
            }),
            BindingKind::Variable => Ok(binding),
        }
    }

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
            || self.record_ids.contains_key(&name.text)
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
            Type::List(_) | Type::Boolean | Type::Dictionary(..) | Type::Record(_) => {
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
            Type::Record(id) => ValueType::Record(id),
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
            self.require_type(&key, key_type.kind())?;
            let value = self.expression(value)?;
            self.require_type(&value, value_type.kind())?;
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
        let (key_type, value_type) = self.dictionary_types(&source)?;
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

    fn membership(
        &mut self,
        source: Expression,
        key: Expression,
    ) -> Result<(Value, Type), Diagnostic> {
        let source = Box::new(self.expression(source)?);
        let (key_type, _) = self.dictionary_types(&source)?;
        let key = self.checked_operand(key, key_type)?;
        Ok((Value::HasKey { source, key }, Type::Boolean))
    }

    fn dictionary_lookup(
        &mut self,
        key: Expression,
        source: Expression,
        fallback: Expression,
    ) -> Result<(Value, Type), Diagnostic> {
        let key = Box::new(self.expression(key)?);
        let source = Box::new(self.expression(source)?);
        let (key_type, value_type) = self.dictionary_types(&source)?;
        self.require_type(&key, key_type)?;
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
        let item = self.list_item_type(&source)?;
        Ok((Box::new(source), item))
    }

    fn list(&mut self, items: Vec<Expression>) -> Result<(Value, Type), Diagnostic> {
        let mut values = Vec::with_capacity(items.len());
        let mut item_type = ItemType::Integer;
        for (index, item) in items.into_iter().enumerate() {
            let value = self.expression(item)?;
            if index == 0 {
                item_type = match value.kind {
                    Type::Text => ItemType::Text,
                    Type::Record(id) => ItemType::Record(id),
                    Type::Integer | Type::Boolean | Type::List(_) | Type::Dictionary(..) => {
                        ItemType::Integer
                    }
                };
            }
            self.require_type(&value, item_type.kind())?;
            values.push(value);
        }
        Ok((Value::List(values), Type::List(item_type)))
    }

    fn length(
        &mut self,
        source: Expression,
        position: Position,
    ) -> Result<(Value, Type), Diagnostic> {
        let source = Box::new(self.expression(source)?);
        if let Type::Record(_) = source.kind {
            let name = Name {
                text: String::from("length"),
                position,
            };
            let (field, kind) = self.field_of(source.kind, source.position, &name)?;
            return Ok((Value::Field { source, field }, kind));
        }
        self.list_item_type(&source)?;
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
        let item = self.list_item_type(&source)?;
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
        self.require_type(&operand, kind)?;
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
            ExpressionKind::HasKey { source, key } => self.membership(*source, *key)?,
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
            ExpressionKind::ListLength(source) => self.length(*source, position)?,
            ExpressionKind::ListItem { index, source } => self.list_item(*index, *source)?,
            ExpressionKind::EndItem { end, source } => self.end_item(end, *source)?,
            ExpressionKind::Append { source, value } => {
                self.list_append(*source, *value, position)?
            }
            ExpressionKind::RemoveEnd { source, end } => self.list_removal(*source, end)?,
            ExpressionKind::Negate(value) => (
                Value::Negate(self.checked_operand(*value, Type::Integer)?),
                Type::Integer,
            ),
            ExpressionKind::Not(value) => (
                Value::Not(self.checked_operand(*value, Type::Boolean)?),
                Type::Boolean,
            ),
            ExpressionKind::Binary {
                left,
                operator,
                right,
            } => self.binary(*left, operator, *right, position)?,
            ExpressionKind::Call { name, arguments } => self.call(name, arguments)?,
            ExpressionKind::Record { record, values } => {
                self.record_value(record, values, position)?
            }
            ExpressionKind::Field { name, source } => self.field_read(name, *source)?,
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

    fn call(
        &mut self,
        name: Name,
        arguments: Vec<Expression>,
    ) -> Result<(Value, Type), Diagnostic> {
        let Some(signature) = self.functions.get(&name.text) else {
            return Err(self.unknown_function(name));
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
            self.require_type(&value, parameter)?;
            values.push(value);
        }
        Ok((
            Value::Call {
                function,
                arguments: values,
            },
            result,
        ))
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
                    self.label(left.kind),
                    self.label(right.kind)
                ),
            ));
        }
        if left.kind != right.kind {
            return Err(Diagnostic::syntax(
                position,
                format!(
                    "cannot compare {} with {}",
                    self.label(left.kind),
                    self.label(right.kind)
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
        self.require_type(&source, Type::List(ItemType::Integer))?;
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
                    self.require_type(&value, Type::Boolean)?;
                    TypedStage::Keep(value)
                }
                Stage::Transform(expression) => {
                    let value = self.scoped(item_scope, |this| this.expression(expression))?;
                    self.require_type(&value, Type::Integer)?;
                    TypedStage::Transform(value)
                }
                Stage::Take { count, position } => {
                    let count = self.expression(count)?;
                    self.require_type(&count, Type::Integer)?;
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
        self.require_type(&condition, Type::Boolean)?;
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

    fn read(
        &mut self,
        position: Position,
        name: Name,
        input: Input,
        kind: Type,
        type_position: Position,
    ) -> Result<ValidatedStatement, Diagnostic> {
        self.require_available(&name)?;
        match input {
            Input::Argument(number) => {
                let argument_type = match kind {
                    Type::Text => ItemType::Text,
                    Type::Integer => ItemType::Integer,
                    Type::Boolean | Type::List(_) | Type::Dictionary(..) | Type::Record(_) => {
                        return Err(Diagnostic::syntax(
                            type_position,
                            "an argument can be read as Text or Integer",
                        ));
                    }
                };
                let index = self.arguments.len();
                self.arguments.push(Argument {
                    number,
                    name: name.text.clone(),
                    position,
                });
                let id = self.declare(name, BindingKind::Fixed, kind)?;
                Ok(ValidatedStatement::ReadArgument {
                    id,
                    index,
                    kind: argument_type,
                })
            }
            Input::File(path) => {
                let path = self.checked_operand(*path, Type::Text)?;
                if kind != Type::Dictionary(KeyType::Text, ValueType::Integer) {
                    return Err(Diagnostic::syntax(
                        type_position,
                        "a file can be read as Dictionary of Text to Integer",
                    ));
                }
                let id = self.declare(name, BindingKind::Fixed, kind)?;
                Ok(ValidatedStatement::ReadFile { id, path, position })
            }
        }
    }

    fn statement(&mut self, statement: Statement) -> Result<ValidatedStatement, Diagnostic> {
        match statement {
            Statement::Read {
                position,
                name,
                input,
                kind,
                type_position,
            } => self.read(position, name, input, kind, type_position),
            Statement::Declare { kind, name, value } => {
                self.require_available(&name)?;
                let value = self.expression(value)?;
                let id = self.declare(name, kind, value.kind)?;
                Ok(ValidatedStatement::Declare { id, value })
            }
            Statement::Set { name, value } => {
                let binding = self.updatable(&name)?;
                let value = self.expression(value)?;
                self.require_type(&value, binding.kind)?;
                Ok(ValidatedStatement::Set {
                    id: binding.id,
                    value,
                })
            }
            Statement::SetField(update) => self.update_field(*update),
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
                self.require_type(&count, Type::Integer)?;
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
                        let (key_type, value_type) = this.dictionary_types(&source)?;
                        (
                            this.declare(item, BindingKind::Fixed, key_type)?,
                            Some(this.declare(value, BindingKind::Fixed, value_type)?),
                        )
                    } else {
                        let item_type = this.list_item_type(&source)?;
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
                self.require_type(&value, result)?;
                Ok(ValidatedStatement::Return(value))
            }
            Statement::Function(function) => Err(Diagnostic::syntax(
                function.name.position,
                "functions can only be declared at top level",
            )),
            Statement::Record(record) => Err(Diagnostic::syntax(
                record.name.position,
                "records can only be declared at top level",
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

fn check_field_names(record: &Record) -> Result<(), Diagnostic> {
    let mut names = HashSet::new();
    match record
        .fields
        .iter()
        .find(|field| !names.insert(field.name.text.as_str()))
    {
        Some(repeated) => Err(Diagnostic::DuplicateName {
            position: repeated.name.position,
            name: repeated.name.text.clone(),
        }),
        None => Ok(()),
    }
}

fn check_declared_names(statements: &[Statement]) -> Result<(), Diagnostic> {
    let mut names = HashSet::new();
    for statement in statements {
        let name = match statement {
            Statement::Function(function) => &function.name,
            Statement::Record(record) => &record.name,
            Statement::Read { .. }
            | Statement::Declare { .. }
            | Statement::Set { .. }
            | Statement::SetField(_)
            | Statement::Show(_)
            | Statement::If { .. }
            | Statement::While { .. }
            | Statement::Repeat { .. }
            | Statement::ForEach { .. }
            | Statement::Return(_) => continue,
        };
        if !names.insert(name.text.as_str()) {
            return Err(Diagnostic::DuplicateName {
                position: name.position,
                name: name.text.clone(),
            });
        }
    }
    Ok(())
}

fn collect_records(
    statements: Vec<Statement>,
    names: Vec<Name>,
) -> Result<(Vec<Record>, Vec<Statement>), Diagnostic> {
    let mut declarations: Vec<Option<Record>> = names.iter().map(|_| None).collect();
    let mut others = Vec::with_capacity(statements.len());
    for statement in statements {
        if let Statement::Record(record) = statement {
            check_field_names(&record)?;
            let RecordId(id) = record.id;
            declarations[id as usize] = Some(record);
        } else {
            others.push(statement);
        }
    }
    let records = declarations
        .into_iter()
        .zip(names)
        .map(|(declaration, name)| {
            declaration.ok_or(Diagnostic::UnknownRecord {
                position: name.position,
                name: name.text,
            })
        })
        .collect::<Result<_, _>>()?;
    Ok((records, others))
}

fn signatures(statements: &[Statement]) -> HashMap<String, Signature> {
    let mut functions = HashMap::new();
    for statement in statements {
        if let Statement::Function(function) = statement {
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
    functions
}

pub(crate) fn validate(program: Program) -> Result<ValidatedProgram, Diagnostic> {
    check_declared_names(&program.statements)?;
    let (records, statements) = collect_records(program.statements, program.record_names)?;
    let mut validator = Validator {
        record_ids: records
            .iter()
            .map(|record| (record.name.text.clone(), record.id))
            .collect(),
        records,
        arguments: Vec::new(),
        functions: signatures(&statements),
        scopes: vec![HashMap::new()],
        result: None,
        next_id: 0,
    };
    let mut functions = Vec::new();
    let mut top_level = Vec::new();
    for statement in statements {
        match statement {
            Statement::Function(function) => functions.push(validator.function(function)?),
            statement => top_level.push(validator.statement(statement)?),
        }
    }
    Ok(ValidatedProgram {
        records: validator.records,
        arguments: validator.arguments,
        functions,
        statements: top_level,
    })
}
