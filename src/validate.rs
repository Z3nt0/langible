mod marks;
mod operands;
mod resources;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::ast::{
    BinaryOperator, BindingKind, Branch, Expression, ExpressionKind, Fail, FieldUpdate, FileId,
    ForEach, Function, Handler, Input, ItemType, KeyType, ListEnd, Mark, Module, Name, Place,
    Program, Read, Record, RecordId, START_FILE, Stage, Statement, Try, TryBlock, TryHeader,
    Update, Use, ValueType, look_needs_name,
};
use crate::ownership::{self, Declared};
use crate::{Diagnostic, Position};

use resources::require_no_look;

pub(crate) use crate::ast::Type;

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(crate) struct BindingId(pub usize);

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) struct FunctionId(pub usize);

#[derive(Clone)]
pub(crate) struct Callee {
    pub id: FunctionId,
    pub used_file: Option<Rc<str>>,
    pub marks: Rc<[Option<Mark>]>,
}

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
    Change {
        id: BindingId,
        lent: bool,
    },
    Give(BindingId),
    Look {
        id: BindingId,
        lent: bool,
    },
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
        function: Callee,
        arguments: Vec<TypedExpression>,
    },
    Try(Box<TypedTry>),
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

pub(crate) struct TypedCall {
    pub function: Callee,
    pub arguments: Vec<TypedExpression>,
    pub position: Position,
}

pub(crate) struct TypedTry {
    pub call: TypedCall,
    pub handler: TypedHandler,
}

pub(crate) enum TypedHandler {
    Fallback(Box<TypedExpression>),
    PassOn(FailureExit),
}

#[derive(Clone, Copy)]
pub(crate) enum FailureExit {
    Function,
    Program(Position),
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
        position: Position,
        value: TypedExpression,
    },
    SetField {
        id: BindingId,
        position: Position,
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
    Try(Box<ValidatedTry>),
    Return {
        value: TypedExpression,
        can_fail: bool,
    },
    Fail {
        value: TypedExpression,
        exit: FailureExit,
    },
    Release {
        id: BindingId,
        position: Position,
    },
}

pub(crate) struct ValidatedTry {
    pub call: TypedCall,
    pub value: BindingId,
    pub success: Vec<ValidatedStatement>,
    pub problem: Option<BindingId>,
    pub failure: Vec<ValidatedStatement>,
}

pub(crate) struct ValidatedBranch {
    pub condition: TypedExpression,
    pub body: Vec<ValidatedStatement>,
}

pub(crate) struct ValidatedParameter {
    pub id: BindingId,
    pub kind: Type,
    pub mark: Option<Mark>,
}

pub(crate) struct ValidatedFunction {
    pub id: FunctionId,
    pub parameters: Vec<ValidatedParameter>,
    pub result: Type,
    pub failure: Option<RecordId>,
    pub body: Vec<ValidatedStatement>,
}

pub(crate) struct Argument {
    pub number: i64,
    pub name: String,
    pub position: Position,
}

pub(crate) struct DeclaredName {
    pub text: String,
    pub kind: Type,
    pub position: Position,
}

pub(crate) struct ValidatedProgram {
    #[cfg(test)]
    pub names: Vec<DeclaredName>,
    pub records: Vec<Record>,
    pub arguments: Vec<Argument>,
    pub functions: Vec<ValidatedFunction>,
    pub statements: Vec<ValidatedStatement>,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Holder {
    Name,
    LentForLooking,
    LentForChanging,
    View { owner: BindingId, lent: bool },
}

#[derive(Clone, Copy)]
struct Binding {
    id: BindingId,
    mutability: BindingKind,
    kind: Type,
    holder: Holder,
}

#[derive(Clone, Copy)]
struct ParameterType {
    kind: Type,
    mark: Option<Mark>,
}

#[derive(Clone)]
struct Signature {
    callee: Callee,
    parameters: Vec<ParameterType>,
    result: Type,
    failure: Option<RecordId>,
}

struct FallibleSignature {
    callee: Callee,
    parameters: Vec<ParameterType>,
    result: Type,
    failure: RecordId,
}

struct Enclosing {
    name: String,
    result: Type,
    failure: Option<RecordId>,
}

#[derive(Default)]
struct Declarations {
    records: HashMap<String, RecordId>,
    functions: HashMap<String, Signature>,
}

struct Validator {
    file_names: Vec<Rc<str>>,
    declared: Vec<Declarations>,
    records: Vec<Record>,
    record_files: Vec<FileId>,
    record_ids: HashMap<String, RecordId>,
    arguments: Vec<Argument>,
    functions: HashMap<String, Signature>,
    scopes: Vec<HashMap<String, Binding>>,
    enclosing: Option<Enclosing>,
    names: Vec<DeclaredName>,
    mentions: HashMap<BindingId, Option<Mark>>,
    open_stages: usize,
    next_function: usize,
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
            | Value::Change { .. }
            | Value::Give(_)
            | Value::Look { .. }
            | Value::Binary { .. }
            | Value::Call { .. }
            | Value::Try(_)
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

fn dictionary_key_type(key: &TypedExpression) -> Result<KeyType, Diagnostic> {
    match key.kind {
        Type::Text => Ok(KeyType::Text),
        Type::Integer => Ok(KeyType::Integer),
        Type::List(_) | Type::Boolean | Type::Dictionary(..) | Type::Record(_) => Err(
            Diagnostic::syntax(key.position, "dictionary keys must be Text or Integer"),
        ),
    }
}

fn dictionary_value_type(value: &TypedExpression) -> Result<ValueType, Diagnostic> {
    match value.kind {
        Type::Text => Ok(ValueType::Text),
        Type::Integer => Ok(ValueType::Integer),
        Type::Boolean => Ok(ValueType::Boolean),
        Type::List(item) => Ok(ValueType::List(item)),
        Type::Record(id) => Ok(ValueType::Record(id)),
        Type::Dictionary(..) => Err(Diagnostic::syntax(
            value.position,
            "nested dictionaries are not supported",
        )),
    }
}

fn always_returns(statements: &[ValidatedStatement]) -> bool {
    statements.iter().any(|statement| match statement {
        ValidatedStatement::Return { .. } | ValidatedStatement::Fail { .. } => true,
        ValidatedStatement::Try(block) => {
            always_returns(&block.success) && always_returns(&block.failure)
        }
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
        | ValidatedStatement::Release { .. }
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

    fn labels(&self, first: Type, second: Type) -> (String, String) {
        let mut labels = (self.label(first), self.label(second));
        if let (Some(first), Some(second)) = (record_in(first), record_in(second))
            && first != second
            && self.record(first).name.text == self.record(second).name.text
        {
            labels.0.push_str(&self.origin(first));
            labels.1.push_str(&self.origin(second));
        }
        labels
    }

    fn origin(&self, RecordId(id): RecordId) -> String {
        let FileId(file) = self.record_files[id as usize];
        format!(" from \"{}\"", self.file_names[file])
    }

    fn type_mismatch(&self, value: &TypedExpression, expected: Type) -> Diagnostic {
        let (expected_label, found) = self.labels(expected, value.kind);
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

    #[inline(never)]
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
            let (field, field_type) = self.unset_field(kind, position, &name, &mut given)?;
            let value = self.expression(value)?;
            self.require_type(&value, field_type)?;
            typed.push((field, value));
        }
        self.require_all_fields(id, &given, position)?;
        Ok((Value::Record(typed), kind))
    }

    #[inline(never)]
    fn unset_field(
        &self,
        kind: Type,
        position: Position,
        name: &Name,
        given: &mut [bool],
    ) -> Result<(FieldId, Type), Diagnostic> {
        let (field, field_type) = self.field_of(kind, position, name)?;
        if std::mem::replace(&mut given[field.0], true) {
            return Err(Diagnostic::syntax(
                name.position,
                format!("field '{}' already has a value", name.text),
            ));
        }
        Ok((field, field_type))
    }

    #[inline(never)]
    fn require_all_fields(
        &self,
        id: RecordId,
        given: &[bool],
        position: Position,
    ) -> Result<(), Diagnostic> {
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
        Ok(())
    }

    #[inline(never)]
    fn field_read(
        &mut self,
        name: Name,
        source: Box<Expression>,
    ) -> Result<(Value, Type), Diagnostic> {
        let source = self.boxed_expression(source)?;
        let (field, kind) = self.field_of(source.kind, source.position, &name)?;
        Ok((Value::Field { source, field }, kind))
    }

    fn unknown_function(&self, name: &Name) -> Diagnostic {
        let Some(id) = self.record_ids.get(&name.text) else {
            return Diagnostic::UnknownFunction {
                position: name.position,
                name: name.text.clone(),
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

    #[inline(never)]
    #[expect(
        clippy::boxed_local,
        reason = "unboxing in the caller would enlarge a recursive stack frame"
    )]
    fn update_field(&mut self, update: Box<FieldUpdate>) -> Result<ValidatedStatement, Diagnostic> {
        let FieldUpdate {
            field,
            target,
            value,
        } = *update;
        let binding = self.updatable(&target)?;
        let (field, kind) = self.field_of(binding.kind, target.position, &field)?;
        require_no_look(&value)?;
        let value = self.handed_value(value)?;
        self.require_type(&value, kind)?;
        Ok(ValidatedStatement::SetField {
            id: binding.id,
            position: target.position,
            field,
            value,
        })
    }

    fn updatable(&self, name: &Name) -> Result<Binding, Diagnostic> {
        let binding = self.lookup(name)?;
        self.require_no_view(binding, name)?;
        match binding.mutability {
            BindingKind::Fixed => Err(Diagnostic::ImmutableBinding {
                position: name.position,
                name: name.text.clone(),
            }),
            BindingKind::Variable => Ok(binding),
        }
    }

    fn allocate_id(&mut self, name: &Name, kind: Type) -> BindingId {
        let id = BindingId(self.names.len());
        self.names.push(DeclaredName {
            text: name.text.clone(),
            kind,
            position: name.position,
        });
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
        self.declare_held(name, mutability, kind, Holder::Name)
    }

    fn declare_held(
        &mut self,
        name: Name,
        mutability: BindingKind,
        kind: Type,
        holder: Holder,
    ) -> Result<BindingId, Diagnostic> {
        self.require_available(&name)?;
        let id = self.allocate_id(&name, kind);
        let binding = Binding {
            id,
            mutability,
            kind,
            holder,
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

    #[inline(never)]
    fn dictionary(
        &mut self,
        entries: Vec<(Expression, Expression)>,
    ) -> Result<(Value, Type), Diagnostic> {
        let mut typed = Vec::with_capacity(entries.len());
        let mut types = None;
        for (key, value) in entries {
            self.dictionary_entry(&mut typed, key, value, &mut types)?;
        }
        let (key_type, value_type) =
            types.expect("untyped dictionary literals contain at least one entry");
        check_duplicate_keys(&typed)?;
        Ok((
            Value::Dictionary(typed),
            Type::Dictionary(key_type, value_type),
        ))
    }

    #[inline(never)]
    fn dictionary_entry(
        &mut self,
        typed: &mut Vec<(TypedExpression, TypedExpression)>,
        key: Expression,
        value: Expression,
        types: &mut Option<(KeyType, ValueType)>,
    ) -> Result<(), Diagnostic> {
        let key = self.expression(key)?;
        let key_type = self.entry_key_type(&key, *types)?;
        let value = self.expression(value)?;
        let value_type = self.entry_value_type(&value, *types)?;
        *types = Some((key_type, value_type));
        typed.push((key, value));
        Ok(())
    }

    #[inline(never)]
    fn entry_key_type(
        &self,
        key: &TypedExpression,
        types: Option<(KeyType, ValueType)>,
    ) -> Result<KeyType, Diagnostic> {
        let Some((expected, _)) = types else {
            return dictionary_key_type(key);
        };
        self.require_type(key, expected.kind())?;
        Ok(expected)
    }

    #[inline(never)]
    fn entry_value_type(
        &self,
        value: &TypedExpression,
        types: Option<(KeyType, ValueType)>,
    ) -> Result<ValueType, Diagnostic> {
        let Some((_, expected)) = types else {
            self.require_placeable(value, Place::Dictionary)?;
            return dictionary_value_type(value);
        };
        self.require_type(value, expected.kind())?;
        Ok(expected)
    }

    #[inline(never)]
    fn dictionary_update(
        &mut self,
        source: Box<Expression>,
        key: Box<Expression>,
        operation: Update<Expression>,
    ) -> Result<(Value, Type), Diagnostic> {
        let source = self.boxed_expression(source)?;
        let kind = source.kind;
        let (key_type, value_type) = self.dictionary_types(&source)?;
        let key = self.checked_operand(key, key_type)?;
        let operation = match operation {
            Update::Add(value) => Update::Add(self.checked_operand(value, value_type)?),
            Update::Change(value) => Update::Change(self.checked_operand(value, value_type)?),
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

    #[inline(never)]
    fn membership(
        &mut self,
        source: Box<Expression>,
        key: Box<Expression>,
    ) -> Result<(Value, Type), Diagnostic> {
        let source = self.boxed_expression(source)?;
        let (key_type, _) = self.dictionary_types(&source)?;
        let key = self.checked_operand(key, key_type)?;
        Ok((Value::HasKey { source, key }, Type::Boolean))
    }

    #[inline(never)]
    fn dictionary_lookup(
        &mut self,
        key: Box<Expression>,
        source: Box<Expression>,
        fallback: Box<Expression>,
    ) -> Result<(Value, Type), Diagnostic> {
        let key = self.boxed_expression(key)?;
        let source = self.boxed_expression(source)?;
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

    #[inline(never)]
    fn list_operand(
        &mut self,
        source: Box<Expression>,
    ) -> Result<(Box<TypedExpression>, ItemType), Diagnostic> {
        let source = self.boxed_expression(source)?;
        let item = self.list_item_type(&source)?;
        Ok((source, item))
    }

    #[inline(never)]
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
            self.require_item(&value, item_type)?;
            values.push(value);
        }
        Ok((Value::List(values), Type::List(item_type)))
    }

    #[inline(never)]
    fn require_item(&self, value: &TypedExpression, item: ItemType) -> Result<(), Diagnostic> {
        self.require_type(value, item.kind())?;
        self.require_placeable(value, Place::List)
    }

    #[inline(never)]
    fn length(
        &mut self,
        source: Box<Expression>,
        position: Position,
    ) -> Result<(Value, Type), Diagnostic> {
        let source = self.boxed_expression(source)?;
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

    #[inline(never)]
    fn list_item(
        &mut self,
        index: Box<Expression>,
        source: Box<Expression>,
    ) -> Result<(Value, Type), Diagnostic> {
        let index = self.checked_operand(index, Type::Integer)?;
        let (source, item) = self.list_operand(source)?;
        Ok((Value::ListItem { index, source }, item.kind()))
    }

    #[inline(never)]
    fn end_item(
        &mut self,
        end: ListEnd,
        source: Box<Expression>,
    ) -> Result<(Value, Type), Diagnostic> {
        let (source, item) = self.list_operand(source)?;
        Ok((Value::EndItem { end, source }, item.kind()))
    }

    #[inline(never)]
    fn list_append(
        &mut self,
        source: Box<Expression>,
        value: Box<Expression>,
        position: Position,
    ) -> Result<(Value, Type), Diagnostic> {
        let source = self.boxed_expression(source)?;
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

    #[inline(never)]
    fn list_removal(
        &mut self,
        source: Box<Expression>,
        end: ListEnd,
    ) -> Result<(Value, Type), Diagnostic> {
        let (source, _) = self.list_operand(source)?;
        let kind = source.kind;
        Ok((Value::RemoveEnd { source, end }, kind))
    }

    #[inline(never)]
    fn checked_operand(
        &mut self,
        operand: Box<Expression>,
        kind: Type,
    ) -> Result<Box<TypedExpression>, Diagnostic> {
        let operand = self.boxed_expression(operand)?;
        self.require_type(&operand, kind)?;
        Ok(operand)
    }

    fn whole_expression(&mut self, expression: Expression) -> Result<TypedExpression, Diagnostic> {
        self.mentions.clear();
        self.expression(expression)
    }

    fn expression(&mut self, expression: Expression) -> Result<TypedExpression, Diagnostic> {
        let position = expression.position;
        let (value, kind) = self.value(expression.kind, position)?;
        Ok(TypedExpression {
            value,
            kind,
            position,
        })
    }

    fn value(
        &mut self,
        kind: ExpressionKind,
        position: Position,
    ) -> Result<(Value, Type), Diagnostic> {
        match kind {
            ExpressionKind::Text(text) => Ok((Value::Text(text), Type::Text)),
            ExpressionKind::Integer(number) => Ok((Value::Integer(number), Type::Integer)),
            ExpressionKind::Boolean(value) => Ok((Value::Boolean(value), Type::Boolean)),
            ExpressionKind::EmptyList(item) => Ok((Value::List(Vec::new()), Type::List(item))),
            ExpressionKind::EmptyDictionary(key, value) => {
                Ok((Value::Dictionary(Vec::new()), Type::Dictionary(key, value)))
            }
            ExpressionKind::Dictionary(entries) => self.dictionary(entries),
            ExpressionKind::Lookup {
                key,
                source,
                fallback,
            } => self.dictionary_lookup(key, source, fallback),
            ExpressionKind::HasKey { source, key } => self.membership(source, key),
            ExpressionKind::Update {
                source,
                key,
                operation,
            } => self.dictionary_update(source, key, operation),
            ExpressionKind::Name(name) => self.binding_read(name),
            ExpressionKind::Marked(mark, _) => misplaced_mark(Some(mark), position),
            ExpressionKind::Look(_) => misplaced_mark(None, position),
            ExpressionKind::List(items) => self.list(items),
            ExpressionKind::ListLength(source) => self.length(source, position),
            ExpressionKind::ListItem { index, source } => self.list_item(index, source),
            ExpressionKind::EndItem { end, source } => self.end_item(end, source),
            ExpressionKind::Append { source, value } => self.list_append(source, value, position),
            ExpressionKind::RemoveEnd { source, end } => self.list_removal(source, end),
            ExpressionKind::Negate(operand) => self.negation(operand),
            ExpressionKind::Not(operand) => self.inversion(operand),
            ExpressionKind::Binary {
                left,
                operator,
                right,
            } => self.binary(left, operator, right, position),
            ExpressionKind::Call { name, arguments } => self.call(name, arguments),
            ExpressionKind::Try(attempt) => self.attempt(attempt, position),
            ExpressionKind::Record { record, values } => {
                self.record_value(record, values, position)
            }
            ExpressionKind::Field { name, source } => self.field_read(name, source),
            ExpressionKind::Collection {
                item,
                source,
                stages,
            } => self.collection(item, source, stages),
        }
    }

    #[inline(never)]
    fn binding_read(&mut self, name: Name) -> Result<(Value, Type), Diagnostic> {
        let binding = self.lookup(&name)?;
        self.mention(binding.id, None, &name)?;
        Ok((Value::Binding(binding.id), binding.kind))
    }

    #[inline(never)]
    fn negation(&mut self, operand: Box<Expression>) -> Result<(Value, Type), Diagnostic> {
        let operand = self.checked_operand(operand, Type::Integer)?;
        Ok((Value::Negate(operand), Type::Integer))
    }

    #[inline(never)]
    fn inversion(&mut self, operand: Box<Expression>) -> Result<(Value, Type), Diagnostic> {
        let operand = self.checked_operand(operand, Type::Boolean)?;
        Ok((Value::Not(operand), Type::Boolean))
    }

    #[expect(
        clippy::boxed_local,
        reason = "unboxing in the caller would enlarge a recursive stack frame"
    )]
    fn boxed_expression(
        &mut self,
        expression: Box<Expression>,
    ) -> Result<Box<TypedExpression>, Diagnostic> {
        self.expression(*expression).map(Box::new)
    }

    #[inline(never)]
    fn call(
        &mut self,
        name: Name,
        arguments: Vec<Expression>,
    ) -> Result<(Value, Type), Diagnostic> {
        let (function, parameters, result) = self.infallible_signature(&name, arguments.len())?;
        let arguments = self.call_arguments(&name, arguments, parameters)?;
        Ok((
            Value::Call {
                function,
                arguments,
            },
            result,
        ))
    }

    #[inline(never)]
    fn infallible_signature(
        &self,
        name: &Name,
        found: usize,
    ) -> Result<(Callee, Vec<ParameterType>, Type), Diagnostic> {
        let signature = self.signature(name)?;
        if signature.failure.is_some() {
            return Err(Diagnostic::syntax(
                name.position,
                format!(
                    "'{0}' can fail; write 'try {0}(...) otherwise ...' or use a 'try' block",
                    name.text
                ),
            ));
        }
        let parameters = parameters(signature, name, found)?;
        Ok((signature.callee.clone(), parameters, signature.result))
    }

    fn signature(&self, name: &Name) -> Result<&Signature, Diagnostic> {
        self.functions
            .get(&name.text)
            .ok_or_else(|| self.unknown_function(name))
    }

    #[inline(never)]
    fn call_arguments(
        &mut self,
        function: &Name,
        arguments: Vec<Expression>,
        parameters: Vec<ParameterType>,
    ) -> Result<Vec<TypedExpression>, Diagnostic> {
        let mut values = Vec::with_capacity(arguments.len());
        for (argument, parameter) in arguments.into_iter().zip(parameters) {
            self.call_argument(function, argument, parameter, &mut values)?;
        }
        Ok(values)
    }

    #[inline(never)]
    fn call_argument(
        &mut self,
        function: &Name,
        argument: Expression,
        parameter: ParameterType,
        values: &mut Vec<TypedExpression>,
    ) -> Result<(), Diagnostic> {
        if let ExpressionKind::Marked(mark, name) = argument.kind {
            return self.marked_argument(
                function,
                (mark, argument.position),
                name,
                parameter,
                values,
            );
        }
        let value = self.expression(argument)?;
        self.unmarked_argument(function, value, parameter, values)
    }

    #[inline(never)]
    #[expect(
        clippy::boxed_local,
        reason = "unboxing in the caller would enlarge a recursive stack frame"
    )]
    fn attempt(
        &mut self,
        attempt: Box<Try>,
        position: Position,
    ) -> Result<(Value, Type), Diagnostic> {
        let Try {
            function,
            arguments,
            handler,
        } = *attempt;
        let signature = self.fallible_signature(&function, arguments.len(), position)?;
        let arguments = self.call_arguments(&function, arguments, signature.parameters)?;
        let handler = self.handler(
            &function,
            handler,
            (signature.result, signature.failure),
            position,
        )?;
        let call = TypedCall {
            function: signature.callee,
            arguments,
            position: function.position,
        };
        Ok((
            Value::Try(Box::new(TypedTry { call, handler })),
            signature.result,
        ))
    }

    #[inline(never)]
    fn handler(
        &mut self,
        function: &Name,
        handler: Handler,
        (result, failure): (Type, RecordId),
        position: Position,
    ) -> Result<TypedHandler, Diagnostic> {
        match handler {
            Handler::Fallback(fallback) => {
                let fallback = self.checked_operand(fallback, result)?;
                self.require_new_fallback(&fallback)?;
                Ok(TypedHandler::Fallback(fallback))
            }
            Handler::PassOn(passed) => {
                self.require_same_failure(function, failure, passed)?;
                Ok(TypedHandler::PassOn(self.failure_exit(position)))
            }
        }
    }

    #[inline(never)]
    fn fallible_signature(
        &self,
        name: &Name,
        found: usize,
        position: Position,
    ) -> Result<FallibleSignature, Diagnostic> {
        let nothing_to_handle = || {
            Diagnostic::syntax(
                position,
                format!(
                    "'{}' does not declare 'or fails with', so 'try' has nothing to handle",
                    name.text
                ),
            )
        };
        if matches!(name.text.as_str(), "quotient" | "remainder") {
            return Err(nothing_to_handle());
        }
        let signature = self.signature(name)?;
        let failure = signature.failure.ok_or_else(nothing_to_handle)?;
        Ok(FallibleSignature {
            callee: signature.callee.clone(),
            parameters: parameters(signature, name, found)?,
            result: signature.result,
            failure,
        })
    }

    #[inline(never)]
    fn require_same_failure(
        &self,
        function: &Name,
        failure: RecordId,
        position: Position,
    ) -> Result<(), Diagnostic> {
        let Some(enclosing) = &self.enclosing else {
            return Ok(());
        };
        let Some(declared) = enclosing.failure else {
            return Err(self.undeclared_failure(enclosing, failure, position));
        };
        if declared != failure {
            let (failure, declared) = self.labels(Type::Record(failure), Type::Record(declared));
            return Err(Diagnostic::syntax(
                position,
                format!(
                    "'{}' fails with {failure}, but '{}' fails with {declared}; use a 'try' block to change the failure",
                    function.text, enclosing.name
                ),
            ));
        }
        Ok(())
    }

    fn undeclared_failure(
        &self,
        enclosing: &Enclosing,
        failure: RecordId,
        position: Position,
    ) -> Diagnostic {
        Diagnostic::syntax(
            position,
            format!(
                "'{}' does not declare a failure; add 'or fails with {}' after its result type",
                enclosing.name,
                self.record(failure).name.text
            ),
        )
    }

    fn failure_exit(&self, position: Position) -> FailureExit {
        if self.enclosing.is_some() {
            FailureExit::Function
        } else {
            FailureExit::Program(position)
        }
    }

    #[inline(never)]
    fn binary(
        &mut self,
        left: Box<Expression>,
        operator: BinaryOperator,
        right: Box<Expression>,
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

    #[inline(never)]
    fn equality(
        &mut self,
        left: Box<Expression>,
        operator: BinaryOperator,
        right: Box<Expression>,
        position: Position,
    ) -> Result<(Value, Type), Diagnostic> {
        let left = self.boxed_expression(left)?;
        let right = self.boxed_expression(right)?;
        let comparable = |kind: Type| matches!(kind, Type::Integer | Type::Text | Type::Boolean);
        if !comparable(left.kind) || !comparable(right.kind) {
            let (left, right) = self.labels(left.kind, right.kind);
            return Err(Diagnostic::syntax(
                position,
                format!(
                    "cannot compare {left} with {right}; 'is' compares integers, text, or Booleans"
                ),
            ));
        }
        if left.kind != right.kind {
            let (left, right) = self.labels(left.kind, right.kind);
            return Err(Diagnostic::syntax(
                position,
                format!("cannot compare {left} with {right}"),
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

    #[inline(never)]
    fn collection(
        &mut self,
        item: Name,
        source: Box<Expression>,
        stages: Vec<Stage>,
    ) -> Result<(Value, Type), Diagnostic> {
        let source = self.boxed_expression(source)?;
        self.require_type(&source, Type::List(ItemType::Integer))?;
        self.require_available(&item)?;
        let id = self.allocate_id(&item, Type::Integer);
        let item_binding = Binding {
            id,
            mutability: BindingKind::Fixed,
            kind: Type::Integer,
            holder: Holder::Name,
        };
        let mut typed_stages = Vec::with_capacity(stages.len());
        for stage in stages {
            self.open_stages += 1;
            typed_stages.push(self.stage(&item.text, item_binding, stage)?);
            self.open_stages -= 1;
        }
        Ok((
            Value::Collection {
                item: id,
                source,
                stages: typed_stages,
            },
            Type::List(ItemType::Integer),
        ))
    }

    #[inline(never)]
    fn stage(
        &mut self,
        item: &str,
        binding: Binding,
        stage: Stage,
    ) -> Result<TypedStage, Diagnostic> {
        match stage {
            Stage::Keep(expression) => self
                .item_expression(item, binding, expression, Type::Boolean)
                .map(TypedStage::Keep),
            Stage::Transform(expression) => self
                .item_expression(item, binding, expression, Type::Integer)
                .map(TypedStage::Transform),
            Stage::Take { count, position } => self.take_stage(count, position),
            Stage::Sort => Ok(TypedStage::Sort),
        }
    }

    #[inline(never)]
    fn item_expression(
        &mut self,
        item: &str,
        binding: Binding,
        expression: Expression,
        kind: Type,
    ) -> Result<TypedExpression, Diagnostic> {
        let item_scope = HashMap::from([(item.to_owned(), binding)]);
        let value = self.scoped(item_scope, |this| this.expression(expression))?;
        self.require_type(&value, kind)?;
        Ok(value)
    }

    #[inline(never)]
    fn take_stage(
        &mut self,
        count: Expression,
        position: Position,
    ) -> Result<TypedStage, Diagnostic> {
        let count = self.expression(count)?;
        self.require_type(&count, Type::Integer)?;
        Ok(TypedStage::Take { count, position })
    }

    fn condition(&mut self, condition: Expression) -> Result<TypedExpression, Diagnostic> {
        let condition = self.whole_expression(condition)?;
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
        let mut validated = Vec::with_capacity(statements.len());
        for statement in statements {
            validated.push(self.statement(statement)?);
        }
        Ok(validated)
    }

    #[inline(never)]
    #[expect(
        clippy::boxed_local,
        reason = "unboxing in the caller would enlarge a recursive stack frame"
    )]
    fn read(&mut self, read: Box<Read>) -> Result<ValidatedStatement, Diagnostic> {
        let Read {
            position,
            name,
            input,
            kind,
            type_position,
        } = *read;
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
                self.mentions.clear();
                let path = self.checked_operand(path, Type::Text)?;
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
            Statement::Read(read) => self.read(read),
            Statement::Declare { kind, name, value } => self.declaration(kind, name, value),
            Statement::Set { name, value } => self.update_binding(name, value),
            Statement::SetField(update) => self.update_field(update),
            Statement::Show(value) => self.show(value),
            Statement::If {
                branches,
                else_body,
            } => self.if_statement(branches, else_body),
            Statement::While { condition, body } => self.while_statement(condition, body),
            Statement::Repeat { count, body } => self.repeat_statement(count, body),
            Statement::ForEach(for_each) => self.for_statement(for_each),
            Statement::Try(block) => self.try_statement(block),
            Statement::Return(value) => self.return_statement(value),
            Statement::Fail(fail) => self.fail_statement(fail),
            Statement::Release(name) => self.release_statement(name),
            Statement::Function(function) => Err(misplaced(&function.name, "functions")),
            Statement::Record(record) => Err(misplaced(&record.name, "records")),
        }
    }

    #[inline(never)]
    fn declaration(
        &mut self,
        kind: BindingKind,
        name: Name,
        value: Expression,
    ) -> Result<ValidatedStatement, Diagnostic> {
        self.require_available(&name)?;
        let value = self.handed_value(value)?;
        let holder = self.holder_of(&value, kind, &name)?;
        let id = self.declare_held(name, kind, value.kind, holder)?;
        Ok(ValidatedStatement::Declare { id, value })
    }

    #[inline(never)]
    fn update_binding(
        &mut self,
        name: Name,
        value: Expression,
    ) -> Result<ValidatedStatement, Diagnostic> {
        let binding = self.updatable(&name)?;
        require_no_look(&value)?;
        let value = self.handed_value(value)?;
        self.require_type(&value, binding.kind)?;
        self.require_no_copy(&value)?;
        Ok(ValidatedStatement::Set {
            id: binding.id,
            position: name.position,
            value,
        })
    }

    #[inline(never)]
    fn show(&mut self, value: Expression) -> Result<ValidatedStatement, Diagnostic> {
        Ok(ValidatedStatement::Show(self.whole_expression(value)?))
    }

    #[inline(never)]
    fn if_statement(
        &mut self,
        branches: Vec<Branch>,
        else_body: Option<Vec<Statement>>,
    ) -> Result<ValidatedStatement, Diagnostic> {
        let mut validated = Vec::with_capacity(branches.len());
        for Branch { condition, body } in branches {
            let condition = self.condition(condition)?;
            let body = self.block(body)?;
            validated.push(ValidatedBranch { condition, body });
        }
        let else_body = match else_body {
            Some(body) => Some(self.block(body)?),
            None => None,
        };
        Ok(ValidatedStatement::If {
            branches: validated,
            else_body,
        })
    }

    #[inline(never)]
    fn while_statement(
        &mut self,
        condition: Expression,
        body: Vec<Statement>,
    ) -> Result<ValidatedStatement, Diagnostic> {
        Ok(ValidatedStatement::While {
            condition: self.condition(condition)?,
            body: self.block(body)?,
        })
    }

    #[inline(never)]
    fn repeat_statement(
        &mut self,
        count: Expression,
        body: Vec<Statement>,
    ) -> Result<ValidatedStatement, Diagnostic> {
        let count = self.whole_expression(count)?;
        self.require_type(&count, Type::Integer)?;
        Ok(ValidatedStatement::Repeat {
            count,
            body: self.block(body)?,
        })
    }

    #[inline(never)]
    fn for_statement(&mut self, for_each: Box<ForEach>) -> Result<ValidatedStatement, Diagnostic> {
        let ForEach {
            item,
            value,
            source,
            body,
        } = *for_each;
        let source = self.whole_expression(source)?;
        self.scoped(HashMap::new(), |this| {
            let (item, value) = this.loop_bindings(item, value, &source)?;
            Ok(ValidatedStatement::ForEach {
                item,
                value,
                source,
                body: this.statements(body)?,
            })
        })
    }

    #[inline(never)]
    fn loop_bindings(
        &mut self,
        item: Name,
        value: Option<Name>,
        source: &TypedExpression,
    ) -> Result<(BindingId, Option<BindingId>), Diagnostic> {
        let Some(value) = value else {
            let item_type = self.list_item_type(source)?;
            let item = self.declare(item, BindingKind::Fixed, item_type.kind())?;
            return Ok((item, None));
        };
        let (key_type, value_type) = self.dictionary_types(source)?;
        let item = self.declare(item, BindingKind::Fixed, key_type)?;
        let value = self.declare(value, BindingKind::Fixed, value_type)?;
        Ok((item, Some(value)))
    }

    #[inline(never)]
    fn return_statement(&mut self, value: Expression) -> Result<ValidatedStatement, Diagnostic> {
        let value = self.whole_expression(value)?;
        let Some(enclosing) = &self.enclosing else {
            return Err(Diagnostic::syntax(
                value.position,
                "return is only allowed inside a function",
            ));
        };
        self.require_type(&value, enclosing.result)?;
        self.require_returnable(&value)?;
        let can_fail = enclosing.failure.is_some();
        Ok(ValidatedStatement::Return { value, can_fail })
    }

    #[inline(never)]
    #[expect(
        clippy::boxed_local,
        reason = "unboxing in the caller would enlarge a recursive stack frame"
    )]
    fn fail_statement(&mut self, fail: Box<Fail>) -> Result<ValidatedStatement, Diagnostic> {
        let Fail { value, position } = *fail;
        let value = self.whole_expression(value)?;
        if let Some(Enclosing {
            failure: Some(declared),
            ..
        }) = &self.enclosing
        {
            self.require_type(&value, Type::Record(*declared))?;
        }
        let Type::Record(failure) = value.kind else {
            return Err(Diagnostic::syntax(
                value.position,
                format!("expected a record, found {}", self.label(value.kind)),
            ));
        };
        self.require_placeable(&value, Place::Failure)?;
        if let Some(enclosing) = &self.enclosing
            && enclosing.failure.is_none()
        {
            return Err(self.undeclared_failure(enclosing, failure, position));
        }
        let exit = self.failure_exit(position);
        Ok(ValidatedStatement::Fail { value, exit })
    }

    #[inline(never)]
    fn try_statement(&mut self, block: Box<TryBlock>) -> Result<ValidatedStatement, Diagnostic> {
        let (mut validated, failure) = self.open_success_branch(block.header)?;
        validated.success = self.statements(block.success)?;
        self.scopes.pop();
        validated.problem = self.open_failure_branch(block.problem, failure)?;
        validated.failure = self.statements(block.failure)?;
        self.scopes.pop();
        Ok(ValidatedStatement::Try(validated))
    }

    #[inline(never)]
    fn open_success_branch(
        &mut self,
        header: TryHeader,
    ) -> Result<(Box<ValidatedTry>, RecordId), Diagnostic> {
        let TryHeader {
            position,
            function,
            arguments,
            value,
        } = header;
        let signature = self.fallible_signature(&function, arguments.len(), position)?;
        self.mentions.clear();
        let call = TypedCall {
            function: signature.callee,
            arguments: self.call_arguments(&function, arguments, signature.parameters)?,
            position: function.position,
        };
        self.scopes.push(HashMap::new());
        let validated = ValidatedTry {
            call,
            value: self.declare(value, BindingKind::Fixed, signature.result)?,
            success: Vec::new(),
            problem: None,
            failure: Vec::new(),
        };
        Ok((Box::new(validated), signature.failure))
    }

    #[inline(never)]
    fn open_failure_branch(
        &mut self,
        problem: Option<Name>,
        failure: RecordId,
    ) -> Result<Option<BindingId>, Diagnostic> {
        self.scopes.push(HashMap::new());
        problem
            .map(|name| self.declare(name, BindingKind::Fixed, Type::Record(failure)))
            .transpose()
    }

    fn function(&mut self, function: Function) -> Result<ValidatedFunction, Diagnostic> {
        let id = self
            .functions
            .get(&function.name.text)
            .map(|signature| signature.callee.id)
            .expect("function signatures are collected before bodies are validated");
        let outer_scopes = std::mem::replace(&mut self.scopes, vec![HashMap::new()]);
        self.enclosing = Some(Enclosing {
            name: function.name.text.clone(),
            result: function.result,
            failure: function.failure,
        });
        let validated = self.function_body(function, id);
        self.enclosing = None;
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
            parameters.push(self.parameter(parameter)?);
        }
        let body = self.statements(function.body)?;
        if !always_returns(&body) {
            return Err(Diagnostic::MissingReturn {
                position: function.name.position,
                name: function.name.text,
                can_fail: function.failure.is_some(),
            });
        }
        Ok(ValidatedFunction {
            id,
            parameters,
            result: function.result,
            failure: function.failure,
            body,
        })
    }
}

fn parameters(
    signature: &Signature,
    name: &Name,
    found: usize,
) -> Result<Vec<ParameterType>, Diagnostic> {
    if found != signature.parameters.len() {
        return Err(Diagnostic::ArgumentCount {
            position: name.position,
            name: name.text.clone(),
            expected: signature.parameters.len(),
            found,
        });
    }
    Ok(signature.parameters.clone())
}

#[inline(never)]
fn misplaced_mark(mark: Option<Mark>, position: Position) -> Result<(Value, Type), Diagnostic> {
    Err(match mark {
        Some(mark) => mark.needs_name(position),
        None => look_needs_name(position),
    })
}

#[inline(never)]
fn misplaced(name: &Name, declarations: &str) -> Diagnostic {
    Diagnostic::syntax(
        name.position,
        format!("{declarations} can only be declared at top level"),
    )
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

fn record_in(kind: Type) -> Option<RecordId> {
    match kind {
        Type::Record(id)
        | Type::List(ItemType::Record(id))
        | Type::Dictionary(_, ValueType::Record(id) | ValueType::List(ItemType::Record(id))) => {
            Some(id)
        }
        Type::Text
        | Type::Integer
        | Type::Boolean
        | Type::List(ItemType::Integer | ItemType::Text)
        | Type::Dictionary(
            _,
            ValueType::Text
            | ValueType::Integer
            | ValueType::Boolean
            | ValueType::List(ItemType::Integer | ItemType::Text),
        ) => None,
    }
}

fn check_declared_names(uses: &[Use], statements: &[Statement]) -> Result<(), Diagnostic> {
    let mut names: HashSet<_> = uses
        .iter()
        .flat_map(|line| &line.names)
        .map(|name| name.text.as_str())
        .collect();
    for statement in statements {
        let name = match statement {
            Statement::Function(function) => &function.name,
            Statement::Record(record) => &record.name,
            Statement::Read(_)
            | Statement::Declare { .. }
            | Statement::Set { .. }
            | Statement::SetField(_)
            | Statement::Show(_)
            | Statement::If { .. }
            | Statement::While { .. }
            | Statement::Repeat { .. }
            | Statement::ForEach(_)
            | Statement::Try(_)
            | Statement::Return(_)
            | Statement::Fail(_)
            | Statement::Release(_) => continue,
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
    first: usize,
) -> Result<(Vec<Record>, Vec<Statement>), Diagnostic> {
    let mut declarations: Vec<Option<Record>> = names.iter().map(|_| None).collect();
    let mut others = Vec::with_capacity(statements.len());
    for statement in statements {
        if let Statement::Record(record) = statement {
            check_field_names(&record)?;
            let RecordId(id) = record.id;
            declarations[id as usize - first] = Some(record);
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

impl Validator {
    fn new(file_names: Vec<Rc<str>>) -> Self {
        Self {
            declared: file_names.iter().map(|_| Declarations::default()).collect(),
            file_names,
            records: Vec::new(),
            record_files: Vec::new(),
            record_ids: HashMap::new(),
            arguments: Vec::new(),
            functions: HashMap::new(),
            scopes: Vec::new(),
            enclosing: None,
            names: Vec::new(),
            mentions: HashMap::new(),
            open_stages: 0,
            next_function: 0,
        }
    }

    fn module(
        &mut self,
        module: Module,
        functions: &mut Vec<ValidatedFunction>,
    ) -> Result<Vec<ValidatedStatement>, Diagnostic> {
        let Module {
            file,
            used,
            program,
        } = module;
        self.scopes = vec![HashMap::new()];
        self.record_ids.clear();
        self.functions.clear();
        for (line, used) in program.uses.iter().zip(used) {
            self.list_names(line, used)?;
        }
        check_declared_names(&program.uses, &program.statements)?;
        let (records, statements) = collect_records(
            program.statements,
            program.record_names,
            program.first_record,
        )?;
        self.declare_records(file, records);
        self.check_record_uses(&program.record_uses)?;
        self.declare_functions(file, &statements);
        let mut top_level = Vec::new();
        for statement in statements {
            match statement {
                Statement::Function(function) => functions.push(self.function(function)?),
                statement => top_level.push(self.statement(statement)?),
            }
        }
        Ok(top_level)
    }

    fn list_names(&mut self, line: &Use, FileId(used): FileId) -> Result<(), Diagnostic> {
        for name in &line.names {
            let declared = &self.declared[used];
            let record = declared.records.get(&name.text).copied();
            let function = declared.functions.get(&name.text).cloned();
            if record.is_none() && function.is_none() {
                return Err(Diagnostic::syntax(
                    name.position,
                    format!(
                        "'{}' has no record or function named '{}'",
                        line.path.text, name.text
                    ),
                ));
            }
            self.require_available(name)?;
            if let Some(record) = record {
                self.record_ids.insert(name.text.clone(), record);
            }
            if let Some(function) = function {
                self.functions.insert(name.text.clone(), function);
            }
        }
        Ok(())
    }

    fn declare_records(&mut self, file: FileId, records: Vec<Record>) {
        for record in records {
            let name = &record.name.text;
            self.record_ids.insert(name.clone(), record.id);
            self.declared[file.0]
                .records
                .insert(name.clone(), record.id);
            self.records.push(record);
            self.record_files.push(file);
        }
    }

    fn declare_functions(&mut self, FileId(file): FileId, statements: &[Statement]) {
        for statement in statements {
            let Statement::Function(function) = statement else {
                continue;
            };
            let id = FunctionId(self.next_function);
            self.next_function += 1;
            let parameters: Vec<_> = function
                .parameters
                .iter()
                .map(|parameter| ParameterType {
                    kind: parameter.kind,
                    mark: parameter.mark.map(|(mark, _)| mark),
                })
                .collect();
            let marks: Rc<[_]> = parameters.iter().map(|parameter| parameter.mark).collect();
            let signature = |used_file| Signature {
                callee: Callee {
                    id,
                    used_file,
                    marks: Rc::clone(&marks),
                },
                parameters: parameters.clone(),
                result: function.result,
                failure: function.failure,
            };
            let name = &function.name.text;
            self.functions.insert(name.clone(), signature(None));
            let from_other_files = signature(Some(Rc::clone(&self.file_names[file])));
            self.declared[file]
                .functions
                .insert(name.clone(), from_other_files);
        }
    }
}

pub(crate) fn validate(program: Program) -> Result<ValidatedProgram, Diagnostic> {
    if let Some(line) = program.uses.first() {
        return Err(Diagnostic::missing_file(
            line.path.position,
            &line.path.text,
        ));
    }
    let module = Module {
        file: START_FILE,
        used: Vec::new(),
        program,
    };
    validate_files(vec![module], vec![Rc::from("")]).map_err(|(_, diagnostic)| diagnostic)
}

pub(crate) fn validate_files(
    modules: Vec<Module>,
    file_names: Vec<Rc<str>>,
) -> Result<ValidatedProgram, (FileId, Diagnostic)> {
    let mut validator = Validator::new(file_names);
    let mut functions = Vec::new();
    let mut statements = Vec::new();
    for module in modules {
        let file = module.file;
        let checked = functions.len();
        let top_level = validator
            .module(module, &mut functions)
            .map_err(|diagnostic| (file, diagnostic))?;
        let declared = Declared {
            names: &validator.names,
            records: &validator.records,
        };
        ownership::check(declared, &functions[checked..], &top_level)
            .map_err(|diagnostic| (file, diagnostic))?;
        statements.extend(top_level);
    }
    Ok(ValidatedProgram {
        #[cfg(test)]
        names: validator.names,
        records: validator.records,
        arguments: validator.arguments,
        functions,
        statements,
    })
}
