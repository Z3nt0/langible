use std::collections::HashSet;

use crate::ast::{BinaryOperator, ListEnd, Record, Type, Update};
use crate::validate::{
    BindingId, FieldId, FunctionId, TypedExpression, TypedStage, ValidatedFunction,
    ValidatedProgram, ValidatedStatement, Value,
};

const PRELUDE: &str = r#"use std::collections::{HashMap, hash_map::Entry};
use std::hash::Hash;
use std::io::{self, Write};
use std::process::ExitCode;

struct _NgblError {
    line: usize,
    column: usize,
    message: String,
}

fn _ngbl_error(line: usize, column: usize, message: impl Into<String>) -> _NgblError {
    _NgblError { line, column, message: message.into() }
}

fn _ngbl_checked(value: Option<i64>, line: usize, column: usize) -> Result<i64, _NgblError> {
    value.ok_or_else(|| _ngbl_error(line, column, "integer overflow"))
}

fn _ngbl_divide(left: i64, right: i64, line: usize, column: usize) -> Result<i64, _NgblError> {
    if right == 0 {
        return Err(_ngbl_error(line, column, "division by zero"));
    }
    _ngbl_checked(left.checked_div(right), line, column)
}

fn _ngbl_remainder(left: i64, right: i64, line: usize, column: usize) -> Result<i64, _NgblError> {
    if right == 0 {
        return Err(_ngbl_error(line, column, "division by zero"));
    }
    _ngbl_checked(left.checked_rem(right), line, column)
}

fn _ngbl_show_list<T: _NgblField>(output: &mut impl Write, values: &[T]) -> io::Result<()> {
    writeln!(output, "{}", values.field())
}

fn _ngbl_list_item<T: Clone>(position: i64, values: &[T], line: usize, column: usize) -> Result<T, _NgblError> {
    position.checked_sub(1)
        .and_then(|offset| usize::try_from(offset).ok())
        .and_then(|offset| values.get(offset))
        .cloned()
        .ok_or_else(|| _ngbl_error(line, column,
            format!("position {position} is out of range for a list of length {}", values.len())))
}

fn _ngbl_end_item<T: Clone>(values: &[T], first: bool, line: usize, column: usize) -> Result<T, _NgblError> {
    let item = if first { values.first() } else { values.last() };
    item.cloned().ok_or_else(|| _ngbl_error(line, column,
        format!("cannot read the {} item of an empty list", _ngbl_end(first))))
}

fn _ngbl_remove_end<T>(values: &mut Vec<T>, first: bool, line: usize, column: usize) -> Result<(), _NgblError> {
    if values.is_empty() {
        return Err(_ngbl_error(line, column,
            format!("cannot remove the {} item of an empty list", _ngbl_end(first))));
    }
    if first {
        values.remove(0);
    } else {
        values.pop();
    }
    Ok(())
}

fn _ngbl_end(first: bool) -> &'static str {
    if first { "first" } else { "last" }
}

trait _NgblField {
    fn field(&self) -> String;
}

impl _NgblField for &str {
    fn field(&self) -> String {
        let mut text = String::from("\"");
        for c in self.chars() {
            match c {
                '"' => text.push_str("\\\""),
                '\\' => text.push_str("\\\\"),
                '\n' => text.push_str("\\n"),
                '\r' => text.push_str("\\r"),
                '\t' => text.push_str("\\t"),
                c => text.push(c),
            }
        }
        text.push('"');
        text
    }
}

impl _NgblField for i64 {
    fn field(&self) -> String { self.to_string() }
}

impl _NgblField for bool {
    fn field(&self) -> String { self.to_string() }
}

impl<T: _NgblField> _NgblField for [T] {
    fn field(&self) -> String {
        let items: Vec<_> = self.iter().map(_NgblField::field).collect();
        format!("[{}]", items.join(", "))
    }
}

impl<T: _NgblField> _NgblField for Vec<T> {
    fn field(&self) -> String {
        self.as_slice().field()
    }
}

#[derive(Clone)]
struct _NgblDictionary<K, V> {
    entries: Vec<(K, V)>,
    positions: HashMap<K, usize>,
}

impl<K, V> _NgblDictionary<K, V> {
    fn with_capacity(capacity: usize) -> Self {
        Self {
            entries: Vec::with_capacity(capacity),
            positions: HashMap::with_capacity(capacity),
        }
    }
}

fn _ngbl_show_dictionary<K: _NgblField, V: _NgblField>(output: &mut impl Write, dictionary: &_NgblDictionary<K, V>) -> io::Result<()> {
    write!(output, "{{")?;
    for (index, (key, value)) in dictionary.entries.iter().enumerate() {
        if index != 0 {
            write!(output, ", ")?;
        }
        write!(output, "{} to {}", key.field(), value.field())?;
    }
    writeln!(output, "}}")
}

fn _ngbl_lookup<K: Eq + Hash, V: Clone>(key: K, dictionary: &_NgblDictionary<K, V>) -> Option<V> {
    _ngbl_index(dictionary, key).map(|index| dictionary.entries[index].1.clone())
}

fn _ngbl_index<K: Eq + Hash, V>(dictionary: &_NgblDictionary<K, V>, key: K) -> Option<usize> {
    dictionary.positions.get(&key).copied()
}

enum _NgblUpdate<V> {
    Add(V),
    Change(V),
    Remove,
}

fn _ngbl_update<K: Eq + Hash + Copy + _NgblField, V>(
    dictionary: &mut _NgblDictionary<K, V>, key: K, operation: _NgblUpdate<V>, line: usize, column: usize,
) -> Result<(), _NgblError> {
    let entries = &mut dictionary.entries;
    match (dictionary.positions.entry(key), operation) {
        (Entry::Vacant(entry), _NgblUpdate::Add(value)) => {
            entry.insert(entries.len());
            entries.push((key, value));
        }
        (Entry::Occupied(entry), _NgblUpdate::Change(value)) => entries[*entry.get()].1 = value,
        (Entry::Occupied(entry), _NgblUpdate::Remove) => {
            let index = entry.remove();
            entries.remove(index);
            for (position, (shifted, _)) in entries.iter().enumerate().skip(index) {
                dictionary.positions.insert(*shifted, position);
            }
        }
        (Entry::Occupied(_), _NgblUpdate::Add(_)) => return Err(_ngbl_error(line, column,
            format!("key {} is already in the dictionary", key.field()))),
        (Entry::Vacant(_), _NgblUpdate::Change(_) | _NgblUpdate::Remove) => return Err(_ngbl_error(line, column,
            format!("key {} is not in the dictionary", key.field()))),
    }
    Ok(())
}

fn _ngbl_enter(depth: usize, line: usize, column: usize) -> Result<usize, _NgblError> {
    if depth >= 128 {
        return Err(_ngbl_error(line, column, "function call depth exceeds 128"));
    }
    Ok(depth + 1)
}
"#;

const PROGRAM_START: &str = r#"
fn _ngbl_program(_output: &mut impl Write) -> Result<(), _NgblError> {
let _depth: usize = 0;
"#;

const ENTRY_POINT: &str = r#"Ok(())
}

fn main() -> ExitCode {
    let result = {
        let mut output = io::stdout().lock();
        _ngbl_program(&mut output)
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            if writeln!(io::stderr().lock(), "runtime error at {}:{}: {}", error.line, error.column, error.message).is_err() {
                return ExitCode::FAILURE;
            }
            ExitCode::FAILURE
        }
    }
}
"#;

fn expression(value: &TypedExpression) -> String {
    let line = value.position.line;
    let column = value.position.column;
    match &value.value {
        Value::Text(text) => format!("{text:?}"),
        Value::Integer(number) if *number == i64::MIN => String::from("i64::MIN"),
        Value::Integer(number) => format!("{number}_i64"),
        Value::Boolean(value) => format!("{value}"),
        Value::Binding(BindingId(id)) => {
            if is_compound(value.kind) {
                format!("_binding_{id}.clone()")
            } else {
                format!("_binding_{id}")
            }
        }
        Value::List(items) => {
            if items.is_empty() {
                format!("Vec::<{}>::new()", item_rust_type(value.kind))
            } else {
                let items: Vec<_> = items.iter().map(expression).collect();
                format!("vec![{}]", items.join(", "))
            }
        }
        Value::ListLength(source) => format!(
            "_ngbl_checked(i64::try_from(({}).len()).ok(), {line}, {column})?",
            reference(source)
        ),
        Value::ListItem { index, source } => format!(
            "_ngbl_list_item({}, {}, {line}, {column})?",
            expression(index),
            reference(source)
        ),
        Value::EndItem { end, source } => end_item(*end, source, line, column),
        Value::Append {
            source,
            value: item,
        } => list_append(value.kind, source, item),
        Value::RemoveEnd { source, end } => list_removal(source, *end, line, column),
        Value::Dictionary(entries) => dictionary(value.kind, entries),
        Value::Lookup {
            key,
            source,
            fallback,
        } => format!(
            "(match _ngbl_lookup({}, {}) {{ Some(_value) => _value, None => {} }})",
            expression(key),
            reference(source),
            expression(fallback)
        ),
        Value::HasKey { source, key } => format!(
            "_ngbl_index({}, {}).is_some()",
            reference(source),
            expression(key)
        ),
        Value::Update {
            source,
            key,
            operation,
        } => {
            format!(
                "{{\nlet mut _entries = {};\n_ngbl_update(&mut _entries, {}, {}, {line}, {column})?;\n_entries\n}}",
                expression(source),
                expression(key),
                update_operation(operation)
            )
        }
        Value::Negate(inner) => format!(
            "_ngbl_checked(({}).checked_neg(), {line}, {column})?",
            expression(inner)
        ),
        Value::Not(inner) => format!("(!{})", expression(inner)),
        Value::Call {
            function: FunctionId(function),
            arguments,
        } => {
            let mut arguments: Vec<_> = arguments
                .iter()
                .map(|argument| {
                    if is_compound(argument.kind) {
                        reference(argument)
                    } else {
                        expression(argument)
                    }
                })
                .collect();
            arguments.push(format!("_ngbl_enter(_depth, {line}, {column})?"));
            format!("_function_{function}({})?", arguments.join(", "))
        }
        Value::Binary {
            left,
            operator,
            right,
        } => {
            let left = expression(left);
            let right = expression(right);
            match operator {
                BinaryOperator::Add => {
                    format!("_ngbl_checked(({left}).checked_add({right}), {line}, {column})?")
                }
                BinaryOperator::Subtract => {
                    format!("_ngbl_checked(({left}).checked_sub({right}), {line}, {column})?")
                }
                BinaryOperator::Multiply => {
                    format!("_ngbl_checked(({left}).checked_mul({right}), {line}, {column})?")
                }
                BinaryOperator::Divide => {
                    format!("_ngbl_divide({left}, {right}, {line}, {column})?")
                }
                BinaryOperator::Remainder => {
                    format!("_ngbl_remainder({left}, {right}, {line}, {column})?")
                }
                BinaryOperator::Equal => format!("({left} == {right})"),
                BinaryOperator::NotEqual => format!("({left} != {right})"),
                BinaryOperator::Less => format!("({left} < {right})"),
                BinaryOperator::LessEqual => format!("({left} <= {right})"),
                BinaryOperator::Greater => format!("({left} > {right})"),
                BinaryOperator::GreaterEqual => format!("({left} >= {right})"),
                BinaryOperator::And => format!("({left} && {right})"),
                BinaryOperator::Or => format!("({left} || {right})"),
            }
        }
        Value::Record(values) => record_value(value.kind, values),
        Value::Field { source, field } => field_read(value.kind, source, *field),
        Value::Collection {
            item,
            source,
            stages,
        } => collection(*item, source, stages),
    }
}

fn dictionary(kind: Type, entries: &[(TypedExpression, TypedExpression)]) -> String {
    let mut rust = format!(
        "{{\nlet mut _entries: {} = _NgblDictionary::with_capacity({});\n",
        kind.rust_type(),
        entries.len()
    );
    for (key, entry) in entries {
        rust.push_str(&format!(
            "_ngbl_update(&mut _entries, {}, _NgblUpdate::Add({}), {}, {})?;\n",
            expression(key),
            expression(entry),
            key.position.line,
            key.position.column
        ));
    }
    rust.push_str("_entries\n}");
    rust
}

fn end_item(end: ListEnd, source: &TypedExpression, line: usize, column: usize) -> String {
    format!(
        "_ngbl_end_item({}, {}, {line}, {column})?",
        reference(source),
        is_first(end)
    )
}

fn list_append(kind: Type, source: &TypedExpression, item: &TypedExpression) -> String {
    format!(
        "{{\nlet mut _items: {} = {};\nlet _value: {} = {};\n_items.push(_value);\n_items\n}}",
        kind.rust_type(),
        expression(source),
        item.kind.rust_type(),
        expression(item)
    )
}

fn list_removal(source: &TypedExpression, end: ListEnd, line: usize, column: usize) -> String {
    format!(
        "{{\nlet mut _items: {} = {};\n_ngbl_remove_end(&mut _items, {}, {line}, {column})?;\n_items\n}}",
        source.kind.rust_type(),
        expression(source),
        is_first(end)
    )
}

fn item_rust_type(kind: Type) -> String {
    match kind {
        Type::List(item) => item.kind().rust_type(),
        Type::Text | Type::Integer | Type::Boolean | Type::Dictionary(..) | Type::Record(_) => {
            unreachable!("list literals always have a list type")
        }
    }
}

fn is_first(end: ListEnd) -> bool {
    matches!(end, ListEnd::First)
}

fn is_compound(kind: Type) -> bool {
    matches!(kind, Type::List(_) | Type::Dictionary(..) | Type::Record(_))
}

fn update_operation(operation: &Update<TypedExpression>) -> String {
    match operation {
        Update::Add(entry) => format!("_NgblUpdate::Add({})", expression(entry)),
        Update::Change(entry) => format!("_NgblUpdate::Change({})", expression(entry)),
        Update::Remove => String::from("_NgblUpdate::Remove"),
    }
}

fn collection(
    BindingId(item): BindingId,
    source: &TypedExpression,
    stages: &[TypedStage],
) -> String {
    let mut rust = format!("{{\nlet mut _items: Vec<i64> = {};\n", expression(source));
    for stage in stages {
        match stage {
            TypedStage::Keep(condition) => {
                rust.push_str(&format!(
                    "{{\nlet mut _next = Vec::<i64>::with_capacity(_items.len());\nfor _binding_{item} in _items {{\nif {} {{ _next.push(_binding_{item}); }}\n}}\n_items = _next;\n}}\n",
                    expression(condition)
                ));
            }
            TypedStage::Transform(value) => {
                rust.push_str(&format!(
                    "{{\nlet mut _next = Vec::<i64>::with_capacity(_items.len());\nfor _binding_{item} in _items {{\n_next.push({});\n}}\n_items = _next;\n}}\n",
                    expression(value)
                ));
            }
            TypedStage::Take { count, position } => {
                rust.push_str(&format!(
                    "{{\nlet _count: i64 = {};\nif _count < 0 {{ return Err(_ngbl_error({}, {}, \"take count must not be negative\")); }}\nlet _limit = match usize::try_from(_count) {{ Ok(value) => value, Err(_) => usize::MAX }};\n_items.truncate(_limit);\n}}\n",
                    expression(count), position.line, position.column
                ));
            }
            TypedStage::Sort => rust.push_str("_items.sort();\n"),
        }
    }
    rust.push_str("_items\n}");
    rust
}

fn record_value(kind: Type, values: &[(FieldId, TypedExpression)]) -> String {
    let fields: Vec<_> = values
        .iter()
        .map(|(FieldId(field), value)| format!("_field_{field}: {}", expression(value)))
        .collect();
    format!("{} {{ {} }}", kind.rust_type(), fields.join(", "))
}

fn field_read(kind: Type, source: &TypedExpression, field: FieldId) -> String {
    match place(source) {
        Some(source) if is_compound(kind) => format!("{}.clone()", field_place(&source, field)),
        Some(source) => field_place(&source, field),
        None => field_place(&format!("({})", expression(source)), field),
    }
}

fn field_place(record: &str, FieldId(field): FieldId) -> String {
    format!("{record}._field_{field}")
}

fn place(value: &TypedExpression) -> Option<String> {
    match &value.value {
        Value::Binding(BindingId(id)) => Some(format!("_binding_{id}")),
        Value::Field { source, field } => place(source).map(|source| field_place(&source, *field)),
        _ => None,
    }
}

fn reference(value: &TypedExpression) -> String {
    match place(value) {
        Some(place) => format!("&{place}"),
        None => format!("&({})", expression(value)),
    }
}

fn collect_updates(statements: &[ValidatedStatement], updated: &mut HashSet<BindingId>) {
    for statement in statements {
        match statement {
            ValidatedStatement::Set { id, .. } | ValidatedStatement::SetField { id, .. } => {
                updated.insert(*id);
            }
            ValidatedStatement::If {
                branches,
                else_body,
            } => {
                for branch in branches {
                    collect_updates(&branch.body, updated);
                }
                if let Some(body) = else_body {
                    collect_updates(body, updated);
                }
            }
            ValidatedStatement::While { body, .. }
            | ValidatedStatement::Repeat { body, .. }
            | ValidatedStatement::ForEach { body, .. } => {
                collect_updates(body, updated);
            }
            ValidatedStatement::Declare { .. }
            | ValidatedStatement::Show(_)
            | ValidatedStatement::Return(_) => {}
        }
    }
}

struct Bindings {
    updated: HashSet<BindingId>,
    parameters: HashSet<BindingId>,
}

fn assignment(target: &str, value: &TypedExpression) -> String {
    update_in_place(target, value).unwrap_or_else(|| format!("{target} = {};\n", expression(value)))
}

fn update_in_place(target: &str, value: &TypedExpression) -> Option<String> {
    let source = match &value.value {
        Value::Update { source, .. }
        | Value::Append { source, .. }
        | Value::RemoveEnd { source, .. } => source,
        _ => return None,
    };
    if place(source).as_deref() != Some(target) {
        return None;
    }
    let line = value.position.line;
    let column = value.position.column;
    match &value.value {
        Value::Update { key, operation, .. } => Some(format!(
            "{{\nlet _key = {};\nlet _operation = {};\n_ngbl_update(&mut {target}, _key, _operation, {line}, {column})?;\n}}\n",
            expression(key),
            update_operation(operation)
        )),
        Value::Append { value: item, .. } => Some(format!(
            "{{\nlet _value: {} = {};\n{target}.push(_value);\n}}\n",
            item.kind.rust_type(),
            expression(item)
        )),
        Value::RemoveEnd { end, .. } => Some(format!(
            "_ngbl_remove_end(&mut {target}, {}, {line}, {column})?;\n",
            is_first(*end)
        )),
        _ => None,
    }
}

fn loop_source(source: &TypedExpression, body: &[ValidatedStatement]) -> String {
    let entries = if matches!(source.kind, Type::Dictionary(..)) {
        ".entries"
    } else {
        ""
    };
    if let Value::Binding(id) = source.value {
        let mut updated = HashSet::new();
        collect_updates(body, &mut updated);
        if !updated.contains(&id) {
            return format!("_binding_{}{entries}.iter().cloned()", id.0);
        }
        return format!("_binding_{}{entries}.clone()", id.0);
    }
    format!("{}{entries}", expression(source))
}

fn returned(value: &TypedExpression, bindings: &Bindings) -> String {
    match value.value {
        Value::Binding(id) if is_compound(value.kind) && !bindings.parameters.contains(&id) => {
            format!("_binding_{}", id.0)
        }
        _ => expression(value),
    }
}

fn statements(rust: &mut String, body: &[ValidatedStatement], bindings: &Bindings) {
    for statement in body {
        match statement {
            ValidatedStatement::Declare {
                id: BindingId(id),
                value,
            } => {
                let mutable = if bindings.updated.contains(&BindingId(*id)) {
                    "mut "
                } else {
                    ""
                };
                rust.push_str(&format!(
                    "let {mutable}_binding_{id}: {} = {};\n",
                    value.kind.rust_type(),
                    expression(value)
                ));
            }
            ValidatedStatement::Set { id, value } => {
                rust.push_str(&assignment(&format!("_binding_{}", id.0), value));
            }
            ValidatedStatement::SetField { id, field, value } => {
                let target = field_place(&format!("_binding_{}", id.0), *field);
                rust.push_str(&assignment(&target, value));
            }
            ValidatedStatement::Show(value) => {
                let operation = match value.kind {
                    Type::Text | Type::Integer | Type::Boolean => {
                        format!("writeln!(_output, \"{{}}\", {})", expression(value))
                    }
                    Type::List(_) => {
                        format!("_ngbl_show_list(_output, {})", reference(value))
                    }
                    Type::Dictionary(..) => {
                        format!("_ngbl_show_dictionary(_output, {})", reference(value))
                    }
                    Type::Record(_) => {
                        format!(
                            "writeln!(_output, \"{{}}\", ({}).field())",
                            reference(value)
                        )
                    }
                };
                rust.push_str(&format!(
                    "{operation}.map_err(|_| _ngbl_error({}, {}, \"could not write output\"))?;\n",
                    value.position.line, value.position.column
                ));
            }
            ValidatedStatement::If {
                branches,
                else_body,
            } => {
                for (index, branch) in branches.iter().enumerate() {
                    let keyword = if index == 0 { "if" } else { "} else if" };
                    rust.push_str(&format!("{keyword} {} {{\n", expression(&branch.condition)));
                    statements(rust, &branch.body, bindings);
                }
                if let Some(body) = else_body {
                    rust.push_str("} else {\n");
                    statements(rust, body, bindings);
                }
                rust.push_str("}\n");
            }
            ValidatedStatement::While { condition, body } => {
                rust.push_str(&format!("while {} {{\n", expression(condition)));
                statements(rust, body, bindings);
                rust.push_str("}\n");
            }
            ValidatedStatement::Repeat { count, body } => {
                rust.push_str(&format!(
                    "{{\nlet _count: i64 = {};\nif _count < 0 {{ return Err(_ngbl_error({}, {}, \"repeat count must not be negative\")); }}\nfor _ in 0.._count {{\n",
                    expression(count),
                    count.position.line,
                    count.position.column
                ));
                statements(rust, body, bindings);
                rust.push_str("}\n}\n");
            }
            ValidatedStatement::ForEach {
                item: BindingId(item),
                value,
                source,
                body,
            } => {
                let pattern = match value {
                    Some(BindingId(value)) => format!("(_binding_{item}, _binding_{value})"),
                    None => format!("_binding_{item}"),
                };
                rust.push_str(&format!(
                    "{{\nlet _source = {};\nfor {pattern} in _source {{\n",
                    loop_source(source, body)
                ));
                statements(rust, body, bindings);
                rust.push_str("}\n}\n");
            }
            ValidatedStatement::Return(value) => {
                rust.push_str(&format!("return Ok({});\n", returned(value, bindings)));
            }
        }
    }
}

fn record(rust: &mut String, record: &Record) {
    let kind = Type::Record(record.id).rust_type();
    let mut declarations = String::new();
    let mut labels = Vec::with_capacity(record.fields.len());
    let mut values = Vec::with_capacity(record.fields.len());
    for (index, field) in record.fields.iter().enumerate() {
        declarations.push_str(&format!("_field_{index}: {},\n", field.kind.rust_type()));
        labels.push(format!("{}: {{}}", field.name.text));
        values.push(format!("self._field_{index}.field()"));
    }
    rust.push_str(&format!(
        "\n#[derive(Clone)]\nstruct {kind} {{\n{declarations}}}\n\nimpl _NgblField for {kind} {{\nfn field(&self) -> String {{\nformat!(\"{}({})\", {})\n}}\n}}\n",
        record.name.text,
        labels.join(", "),
        values.join(", ")
    ));
}

fn function(rust: &mut String, function: &ValidatedFunction, bindings: &Bindings) {
    let FunctionId(id) = function.id;
    let mut parameters: Vec<_> = function
        .parameters
        .iter()
        .map(|(BindingId(binding), kind)| {
            let borrow = if is_compound(*kind) { "&" } else { "" };
            format!("_binding_{binding}: {borrow}{}", kind.rust_type())
        })
        .collect();
    parameters.push(String::from("_depth: usize"));
    rust.push_str(&format!(
        "\nfn _function_{id}({}) -> Result<{}, _NgblError> {{\n",
        parameters.join(", "),
        function.result.rust_type()
    ));
    statements(rust, &function.body, bindings);
    rust.push_str("}\n");
}

pub(crate) fn generate(program: &ValidatedProgram) -> String {
    let mut bindings = Bindings {
        updated: HashSet::new(),
        parameters: HashSet::new(),
    };
    collect_updates(&program.statements, &mut bindings.updated);
    for function in &program.functions {
        collect_updates(&function.body, &mut bindings.updated);
        bindings
            .parameters
            .extend(function.parameters.iter().map(|(id, _)| *id));
    }
    let mut rust = String::from(PRELUDE);
    for declared in &program.records {
        record(&mut rust, declared);
    }
    for validated in &program.functions {
        function(&mut rust, validated, &bindings);
    }
    rust.push_str(PROGRAM_START);
    statements(&mut rust, &program.statements, &bindings);
    rust.push_str(ENTRY_POINT);
    rust
}
