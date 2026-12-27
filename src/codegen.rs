use std::collections::HashSet;

use crate::Position;
use crate::ast::{BinaryOperator, ItemType, ListEnd, Mark, Record, Type, Update};
use crate::prelude;
use crate::validate::{
    Argument, BindingId, Callee, FailureExit, FieldId, FunctionId, TypedCall, TypedExpression,
    TypedHandler, TypedStage, TypedTry, ValidatedFunction, ValidatedParameter, ValidatedProgram,
    ValidatedStatement, ValidatedTry, Value,
};

const PRELUDE: &str = r#"use std::collections::{HashMap, hash_map::Entry};
use std::env;
use std::ffi::OsString;
use std::fs;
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

impl _NgblError {
    fn in_file(self, file: &str) -> Self {
        match self.line {
            0 => self,
            line => _NgblError {
                line: 0,
                column: 0,
                message: format!("runtime error in {file} at {line}:{}: {}", self.column, self.message),
            },
        }
    }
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

struct _NgblArgument {
    number: i64,
    name: &'static str,
    line: usize,
    column: usize,
}

#[cold]
#[inline(never)]
fn _ngbl_arguments(reads: &[_NgblArgument], expected: i64) -> Result<&'static [OsString], _NgblError> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let given = args.len() as i64;
    if given == expected {
        return Ok(args.leak());
    }
    let needed = match expected {
        0 => "no arguments".to_owned(),
        1 => "1 argument".to_owned(),
        n => format!("{n} arguments"),
    };
    let count = if given == 0 { "none".to_owned() } else { given.to_string() };
    let message = format!("this program needs {needed}, but was given {count}");
    if let Some(read) = reads.iter().filter(|read| read.number > given).min_by_key(|read| read.number) {
        return Err(_ngbl_error(read.line, read.column,
            format!("argument {} for '{}' is missing; {message}", read.number, read.name)));
    }
    Err(_NgblError { line: 0, column: 0, message: format!("runtime error: {message}") })
}
"#;

const INPUTS: &str = r#"
enum _NgblIntegerError {
    Invalid,
    OutsideRange,
}

fn _ngbl_integer(value: &str) -> Result<i64, _NgblIntegerError> {
    let digits = value.strip_prefix('-').unwrap_or(value);
    if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return Err(_NgblIntegerError::Invalid);
    }
    value.parse().map_err(|_| _NgblIntegerError::OutsideRange)
}

impl _NgblArgument {
    fn text(&self, args: &'static [OsString]) -> Result<&'static str, _NgblError> {
        args[(self.number - 1) as usize].to_str().ok_or_else(|| _ngbl_error(self.line, self.column,
            format!("argument {} for '{}' is not valid Unicode text", self.number, self.name)))
    }
}

impl _NgblArgument {
    fn integer(&self, args: &'static [OsString]) -> Result<i64, _NgblError> {
        let value = self.text(args)?.trim_matches([' ', '\t']);
        _ngbl_integer(value).map_err(|error| {
            let reason = match error {
                _NgblIntegerError::Invalid => "must be a whole number, but it is",
                _NgblIntegerError::OutsideRange => "is outside the signed 64-bit range:",
            };
            _ngbl_error(self.line, self.column,
                format!("argument {} for '{}' {reason} {}", self.number, self.name, value.field()))
        })
    }
}
"#;

const FILE_INPUT: &str = r#"
fn _ngbl_read_file(path: &str, line: usize, column: usize) -> Result<_NgblDictionary<&'static str, i64>, _NgblError> {
    let display = path.replace('\r', "\\r").replace('\n', "\\n");
    let contents: &'static str = fs::read_to_string(path).map_err(|error| {
        let message = match error.kind() {
            io::ErrorKind::NotFound => format!("could not find the file '{display}'; check the name and the folder the program runs in"),
            io::ErrorKind::InvalidData => format!("the file '{display}' is not UTF-8 text; save it as UTF-8 and try again"),
            _ => format!("could not read the file '{display}': {error}"),
        };
        _ngbl_error(line, column, message)
    })?.leak();
    let contents = contents.strip_prefix('\u{feff}').unwrap_or(contents);
    let mut dictionary = _NgblDictionary::with_capacity(0);
    let mut lines = Vec::new();
    for (index, row) in contents.lines().enumerate() {
        let number = index + 1;
        let row = row.trim_matches([' ', '\t']);
        if row.is_empty() {
            continue;
        }
        let problem = |reason: &str| _ngbl_error(line, column, format!("line {number} of '{display}' {reason}"));
        if row.contains('"') {
            return Err(problem("has a double quote, which is not supported"));
        }
        let Some((name, value)) = row.split_once(',')
            .map(|(name, value)| (name.trim_end_matches([' ', '\t']), value.trim_start_matches([' ', '\t'])))
            .filter(|(name, value)| !name.is_empty() && !value.contains(','))
        else {
            return Err(problem("must have text, one comma, then a whole number"));
        };
        let score = _ngbl_integer(value).map_err(|error| {
            let reason = match error {
                _NgblIntegerError::Invalid => "must have a whole number after the comma, but it has",
                _NgblIntegerError::OutsideRange => "has a number outside the signed 64-bit range:",
            };
            problem(&format!("{reason} {}", value.field()))
        })?;
        if let Some(first) = _ngbl_index(&dictionary, name) {
            return Err(problem(&format!("repeats {} from line {}", name.field(), lines[first])));
        }
        _ngbl_update(&mut dictionary, name, _NgblUpdate::Add(score), line, column)?;
        lines.push(number);
    }
    Ok(dictionary)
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
            let written = match error.line {
                0 => writeln!(io::stderr().lock(), "{}", error.message),
                line => writeln!(io::stderr().lock(), "runtime error at {line}:{}: {}", error.column, error.message),
            };
            if written.is_err() {
                return ExitCode::FAILURE;
            }
            ExitCode::FAILURE
        }
    }
}
"#;

fn expression(value: &TypedExpression) -> String {
    let position = value.position;
    match &value.value {
        Value::Text(text) => text_literal(text),
        Value::Integer(number) => integer_literal(*number),
        Value::Boolean(value) => value.to_string(),
        Value::Binding(id) => binding(value.kind, *id),
        Value::Change { id, lent } => exclusive_reference(*id, *lent),
        Value::Give(id) => given(*id),
        Value::Look { id, lent } => shared_reference(*id, *lent),
        Value::List(items) => list_literal(value.kind, items),
        Value::ListLength(source) => list_length(source, position),
        Value::ListItem { index, source } => list_item(index, source, position),
        Value::EndItem { end, source } => end_item(*end, source, position),
        Value::Append {
            source,
            value: item,
        } => list_append(value.kind, source, item),
        Value::RemoveEnd { source, end } => list_removal(source, *end, position),
        Value::Dictionary(entries) => dictionary(value.kind, entries),
        Value::Lookup {
            key,
            source,
            fallback,
        } => dictionary_lookup(key, source, fallback),
        Value::HasKey { source, key } => membership(source, key),
        Value::Update {
            source,
            key,
            operation,
        } => dictionary_update(source, key, operation, position),
        Value::Negate(operand) => negation(operand, position),
        Value::Not(operand) => inversion(operand),
        Value::Call {
            function,
            arguments,
        } => call(function, arguments, position),
        Value::Binary {
            left,
            operator,
            right,
        } => binary(left, *operator, right, position),
        Value::Try(attempted) => attempt(attempted),
        Value::Record(values) => record_value(value.kind, values),
        Value::Field { source, field } => field_read(value.kind, source, *field),
        Value::Collection {
            item,
            source,
            stages,
        } => collection(*item, source, stages),
    }
}

#[inline(never)]
fn text_literal(text: &str) -> String {
    format!("{text:?}")
}

#[inline(never)]
fn integer_literal(number: i64) -> String {
    if number == i64::MIN {
        return String::from("i64::MIN");
    }
    format!("{number}_i64")
}

#[inline(never)]
fn binding(kind: Type, BindingId(id): BindingId) -> String {
    if is_compound(kind) {
        format!("_binding_{id}.clone()")
    } else {
        format!("_binding_{id}")
    }
}

#[inline(never)]
fn exclusive_reference(BindingId(id): BindingId, lent: bool) -> String {
    if lent {
        format!("&mut *_binding_{id}")
    } else {
        format!("&mut _binding_{id}")
    }
}

#[inline(never)]
fn given(BindingId(id): BindingId) -> String {
    format!("_binding_{id}")
}

#[inline(never)]
fn shared_reference(BindingId(id): BindingId, lent: bool) -> String {
    if lent {
        format!("&*_binding_{id}")
    } else {
        format!("&_binding_{id}")
    }
}

#[inline(never)]
fn list_literal(kind: Type, items: &[TypedExpression]) -> String {
    if items.is_empty() {
        return format!("Vec::<{}>::new()", item_rust_type(kind));
    }
    let mut values = Vec::with_capacity(items.len());
    for item in items {
        values.push(expression(item));
    }
    list_source(items, &values.join(", "))
}

#[inline(never)]
fn list_source(items: &[TypedExpression], values: &str) -> String {
    if items
        .iter()
        .all(|item| matches!(item.value, Value::Integer(_) | Value::Text(_)))
    {
        format!("const {{ &[{values}] }}.to_vec()")
    } else {
        format!("vec![{values}]")
    }
}

#[inline(never)]
fn list_length(source: &TypedExpression, Position { line, column }: Position) -> String {
    format!(
        "_ngbl_checked(i64::try_from(({}).len()).ok(), {line}, {column})?",
        reference(source)
    )
}

#[inline(never)]
fn list_item(
    index: &TypedExpression,
    source: &TypedExpression,
    Position { line, column }: Position,
) -> String {
    format!(
        "_ngbl_list_item({}, {}, {line}, {column})?",
        expression(index),
        reference(source)
    )
}

#[inline(never)]
fn dictionary_lookup(
    key: &TypedExpression,
    source: &TypedExpression,
    fallback: &TypedExpression,
) -> String {
    format!(
        "(match _ngbl_lookup({}, {}) {{ Some(_value) => _value, None => {} }})",
        expression(key),
        reference(source),
        expression(fallback)
    )
}

#[inline(never)]
fn membership(source: &TypedExpression, key: &TypedExpression) -> String {
    format!(
        "_ngbl_index({}, {}).is_some()",
        reference(source),
        expression(key)
    )
}

#[inline(never)]
fn dictionary_update(
    source: &TypedExpression,
    key: &TypedExpression,
    operation: &Update<TypedExpression>,
    Position { line, column }: Position,
) -> String {
    format!(
        "{{\nlet mut _entries = {};\n_ngbl_update(&mut _entries, {}, {}, {line}, {column})?;\n_entries\n}}",
        expression(source),
        expression(key),
        update_operation(operation)
    )
}

#[inline(never)]
fn negation(operand: &TypedExpression, Position { line, column }: Position) -> String {
    format!(
        "_ngbl_checked(({}).checked_neg(), {line}, {column})?",
        expression(operand)
    )
}

#[inline(never)]
fn inversion(operand: &TypedExpression) -> String {
    format!("(!{})", expression(operand))
}

#[inline(never)]
fn call(
    function: &Callee,
    arguments: &[TypedExpression],
    Position { line, column }: Position,
) -> String {
    let mut values = Vec::with_capacity(arguments.len() + 1);
    for (argument, mark) in arguments.iter().zip(function.marks.iter()) {
        let borrows = is_compound(argument.kind) && mark.is_none();
        values.push(if borrows {
            reference(argument)
        } else {
            expression(argument)
        });
    }
    values.push(format!("_ngbl_enter(_depth, {line}, {column})?"));
    let FunctionId(id) = function.id;
    format!(
        "_function_{id}({}){}?",
        values.join(", "),
        error_origin(function)
    )
}

#[inline(never)]
fn error_origin(function: &Callee) -> String {
    match &function.used_file {
        Some(file) => format!(".map_err(|_error| _error.in_file({}))", text_literal(file)),
        None => String::new(),
    }
}

fn attempted_call(attempted: &TypedCall) -> String {
    call(
        &attempted.function,
        &attempted.arguments,
        attempted.position,
    )
}

#[inline(never)]
fn attempt(TypedTry { call, handler }: &TypedTry) -> String {
    let call = attempted_call(call);
    let failed = match handler {
        TypedHandler::Fallback(value) => format!("Err(_) => {}", expression(value)),
        TypedHandler::PassOn(exit) => {
            format!("Err(_failure) => {}", leave(*exit, "_failure", "&_failure"))
        }
    };
    format!("(match {call} {{ Ok(_value) => _value, {failed} }})")
}

fn leave(exit: FailureExit, owned: &str, borrowed: &str) -> String {
    match exit {
        FailureExit::Function => format!("return Ok(Err({owned}))"),
        FailureExit::Program(Position { line, column }) => format!(
            "return Err(_ngbl_error({line}, {column}, format!(\"unhandled failure: {{}}\", ({borrowed}).field())))"
        ),
    }
}

#[inline(never)]
fn binary(
    left: &TypedExpression,
    operator: BinaryOperator,
    right: &TypedExpression,
    position: Position,
) -> String {
    let left = expression(left);
    let right = expression(right);
    binary_operation(&left, operator, &right, position)
}

#[inline(never)]
fn binary_operation(
    left: &str,
    operator: BinaryOperator,
    right: &str,
    Position { line, column }: Position,
) -> String {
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

#[inline(never)]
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

#[inline(never)]
fn end_item(end: ListEnd, source: &TypedExpression, Position { line, column }: Position) -> String {
    format!(
        "_ngbl_end_item({}, {}, {line}, {column})?",
        reference(source),
        is_first(end)
    )
}

#[inline(never)]
fn list_append(kind: Type, source: &TypedExpression, item: &TypedExpression) -> String {
    format!(
        "{{\nlet mut _items: {} = {};\nlet _value: {} = {};\n_items.push(_value);\n_items\n}}",
        kind.rust_type(),
        expression(source),
        item.kind.rust_type(),
        expression(item)
    )
}

#[inline(never)]
fn list_removal(
    source: &TypedExpression,
    end: ListEnd,
    Position { line, column }: Position,
) -> String {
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

#[inline(never)]
fn update_operation(operation: &Update<TypedExpression>) -> String {
    match operation {
        Update::Add(entry) => format!("_NgblUpdate::Add({})", expression(entry)),
        Update::Change(entry) => format!("_NgblUpdate::Change({})", expression(entry)),
        Update::Remove => String::from("_NgblUpdate::Remove"),
    }
}

#[inline(never)]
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

#[inline(never)]
fn record_value(kind: Type, values: &[(FieldId, TypedExpression)]) -> String {
    let mut fields = Vec::with_capacity(values.len());
    for (FieldId(field), value) in values {
        fields.push(format!("_field_{field}: {}", expression(value)));
    }
    format!("{} {{ {} }}", kind.rust_type(), fields.join(", "))
}

#[inline(never)]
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

fn collect_changes(expression: &TypedExpression, updated: &mut HashSet<BindingId>) {
    let mut remaining = vec![expression];
    while let Some(expression) = remaining.pop() {
        if let Value::Change { id, .. } = expression.value {
            updated.insert(id);
        }
        remaining.extend(expression.operands());
    }
}

fn collect_updates(statements: &[ValidatedStatement], updated: &mut HashSet<BindingId>) {
    for statement in statements {
        match statement {
            ValidatedStatement::Set { id, value, .. }
            | ValidatedStatement::SetField { id, value, .. } => {
                updated.insert(*id);
                collect_changes(value, updated);
            }
            ValidatedStatement::If {
                branches,
                else_body,
            } => {
                for branch in branches {
                    collect_changes(&branch.condition, updated);
                    collect_updates(&branch.body, updated);
                }
                if let Some(body) = else_body {
                    collect_updates(body, updated);
                }
            }
            ValidatedStatement::Try(block) => {
                for argument in &block.call.arguments {
                    collect_changes(argument, updated);
                }
                collect_updates(&block.success, updated);
                collect_updates(&block.failure, updated);
            }
            ValidatedStatement::While {
                condition: value,
                body,
            }
            | ValidatedStatement::Repeat { count: value, body }
            | ValidatedStatement::ForEach {
                source: value,
                body,
                ..
            } => {
                collect_changes(value, updated);
                collect_updates(body, updated);
            }
            ValidatedStatement::ReadFile { path: value, .. } => collect_changes(value, updated),
            ValidatedStatement::Declare { value, .. }
            | ValidatedStatement::Show(value)
            | ValidatedStatement::Return { value, .. }
            | ValidatedStatement::Fail { value, .. } => collect_changes(value, updated),
            ValidatedStatement::ReadArgument { .. } | ValidatedStatement::Release { .. } => {}
        }
    }
}

struct Bindings {
    updated: HashSet<BindingId>,
    parameters: HashSet<BindingId>,
    lent_for_changing: HashSet<BindingId>,
}

struct Target {
    name: String,
    stored: String,
}

impl Target {
    fn binding(id: BindingId, bindings: &Bindings) -> Self {
        let name = format!("_binding_{}", id.0);
        let stored = if bindings.lent_for_changing.contains(&id) {
            format!("*{name}")
        } else {
            name.clone()
        };
        Self { name, stored }
    }

    fn field(id: BindingId, field: FieldId) -> Self {
        let name = field_place(&format!("_binding_{}", id.0), field);
        Self {
            stored: name.clone(),
            name,
        }
    }
}

fn assignment(target: &Target, value: &TypedExpression) -> String {
    update_in_place(target, value)
        .unwrap_or_else(|| format!("{} = {};\n", target.stored, expression(value)))
}

#[inline(never)]
fn update_in_place(Target { name, stored }: &Target, value: &TypedExpression) -> Option<String> {
    let source = match &value.value {
        Value::Update { source, .. }
        | Value::Append { source, .. }
        | Value::RemoveEnd { source, .. } => source,
        _ => return None,
    };
    if place(source).as_deref() != Some(name) {
        return None;
    }
    let line = value.position.line;
    let column = value.position.column;
    match &value.value {
        Value::Update { key, operation, .. } => Some(format!(
            "{{\nlet _key = {};\nlet _operation = {};\n_ngbl_update(&mut {stored}, _key, _operation, {line}, {column})?;\n}}\n",
            expression(key),
            update_operation(operation)
        )),
        Value::Append { value: item, .. } => Some(format!(
            "{{\nlet _value: {} = {};\n{name}.push(_value);\n}}\n",
            item.kind.rust_type(),
            expression(item)
        )),
        Value::RemoveEnd { end, .. } => Some(format!(
            "_ngbl_remove_end(&mut {stored}, {}, {line}, {column})?;\n",
            is_first(*end)
        )),
        _ => None,
    }
}

#[inline(never)]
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
            ValidatedStatement::ReadArgument { id, index, kind } => {
                argument_read(rust, *id, *index, *kind);
            }
            ValidatedStatement::ReadFile { id, path, position } => {
                file_read(rust, *id, path, *position);
            }
            ValidatedStatement::Declare { id, value } => declaration(rust, *id, value, bindings),
            ValidatedStatement::Set { id, value, .. } => {
                rust.push_str(&assignment(&Target::binding(*id, bindings), value));
            }
            ValidatedStatement::SetField {
                id, field, value, ..
            } => {
                rust.push_str(&assignment(&Target::field(*id, *field), value));
            }
            ValidatedStatement::Show(value) => show(rust, value),
            ValidatedStatement::If {
                branches,
                else_body,
            } => {
                for (index, branch) in branches.iter().enumerate() {
                    branch_header(rust, index, &branch.condition);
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
                repeat_header(rust, count);
                statements(rust, body, bindings);
                rust.push_str("}\n}\n");
            }
            ValidatedStatement::ForEach {
                item,
                value,
                source,
                body,
            } => {
                loop_header(rust, *item, *value, &loop_source(source, body));
                statements(rust, body, bindings);
                rust.push_str("}\n}\n");
            }
            ValidatedStatement::Try(block) => {
                try_header(rust, block);
                statements(rust, &block.success, bindings);
                failure_header(rust, block.problem);
                statements(rust, &block.failure, bindings);
                rust.push_str("}\n}\n}\n");
            }
            ValidatedStatement::Return { value, can_fail } => {
                return_statement(rust, value, *can_fail, bindings);
            }
            ValidatedStatement::Fail { value, exit } => {
                fail_statement(rust, value, *exit, bindings);
            }
            ValidatedStatement::Release { id, .. } => {
                rust.push_str(&format!("drop(_binding_{});\n", id.0));
            }
        }
    }
}

#[inline(never)]
fn try_header(rust: &mut String, block: &ValidatedTry) {
    rust.push_str(&format!(
        "{{\nlet _outcome = {};\nmatch _outcome {{\nOk(_binding_{}) => {{\n",
        attempted_call(&block.call),
        block.value.0
    ));
}

#[inline(never)]
fn failure_header(rust: &mut String, problem: Option<BindingId>) {
    let pattern = match problem {
        Some(BindingId(id)) => format!("_binding_{id}"),
        None => String::from("_"),
    };
    rust.push_str(&format!("}}\nErr({pattern}) => {{\n"));
}

#[inline(never)]
fn return_statement(
    rust: &mut String,
    value: &TypedExpression,
    can_fail: bool,
    bindings: &Bindings,
) {
    let value = returned(value, bindings);
    if can_fail {
        rust.push_str(&format!("return Ok(Ok({value}));\n"));
    } else {
        rust.push_str(&format!("return Ok({value});\n"));
    }
}

#[inline(never)]
fn fail_statement(
    rust: &mut String,
    value: &TypedExpression,
    exit: FailureExit,
    bindings: &Bindings,
) {
    let leaving = leave(exit, &returned(value, bindings), &reference(value));
    rust.push_str(&format!("{leaving};\n"));
}

#[inline(never)]
fn argument_read(rust: &mut String, BindingId(id): BindingId, index: usize, kind: ItemType) {
    let method = match kind {
        ItemType::Text => "text",
        ItemType::Integer => "integer",
        ItemType::Record(_) => unreachable!("arguments are read as Text or Integer"),
    };
    rust.push_str(&format!(
        "let _binding_{id} = _READS[{index}].{method}(_args)?;\n"
    ));
}

#[inline(never)]
fn file_read(
    rust: &mut String,
    BindingId(id): BindingId,
    path: &TypedExpression,
    Position { line, column }: Position,
) {
    rust.push_str(&format!(
        "let _binding_{id} = _ngbl_read_file({}, {line}, {column})?;\n",
        expression(path)
    ));
}

#[inline(never)]
fn declaration(rust: &mut String, id: BindingId, value: &TypedExpression, bindings: &Bindings) {
    let mutable = if bindings.updated.contains(&id) {
        "mut "
    } else {
        ""
    };
    let borrow = if matches!(value.value, Value::Look { .. }) {
        "&"
    } else {
        ""
    };
    rust.push_str(&format!(
        "let {mutable}_binding_{}: {borrow}{} = {};\n",
        id.0,
        value.kind.rust_type(),
        expression(value)
    ));
}

#[inline(never)]
fn show(rust: &mut String, value: &TypedExpression) {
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

#[inline(never)]
fn branch_header(rust: &mut String, index: usize, condition: &TypedExpression) {
    let keyword = if index == 0 { "if" } else { "} else if" };
    rust.push_str(&format!("{keyword} {} {{\n", expression(condition)));
}

#[inline(never)]
fn repeat_header(rust: &mut String, count: &TypedExpression) {
    rust.push_str(&format!(
        "{{\nlet _count: i64 = {};\nif _count < 0 {{ return Err(_ngbl_error({}, {}, \"repeat count must not be negative\")); }}\nfor _ in 0.._count {{\n",
        expression(count),
        count.position.line,
        count.position.column
    ));
}

#[inline(never)]
fn loop_header(
    rust: &mut String,
    BindingId(item): BindingId,
    value: Option<BindingId>,
    source: &str,
) {
    let pattern = match value {
        Some(BindingId(value)) => format!("(_binding_{item}, _binding_{value})"),
        None => format!("_binding_{item}"),
    };
    rust.push_str(&format!(
        "{{\nlet _source = {source};\nfor {pattern} in _source {{\n"
    ));
}

fn record(rust: &mut String, record: &Record) {
    let mut declarations = String::new();
    for (index, field) in record.fields.iter().enumerate() {
        declarations.push_str(&format!("_field_{index}: {},\n", field.kind.rust_type()));
    }
    let copied = if record.resource {
        ""
    } else {
        "#[derive(Clone)]\n"
    };
    rust.push_str(&format!(
        "\n{copied}struct {} {{\n{declarations}}}\n",
        Type::Record(record.id).rust_type()
    ));
}

fn record_display(helpers: &mut String, record: &Record) {
    let mut labels = Vec::with_capacity(record.fields.len());
    let mut values = Vec::with_capacity(record.fields.len());
    for (index, field) in record.fields.iter().enumerate() {
        labels.push(format!("{}: {{}}", field.name.text));
        values.push(format!("self._field_{index}.field()"));
    }
    helpers.push_str(&format!(
        "\nimpl _NgblField for {} {{\nfn field(&self) -> String {{\nformat!(\"{}({})\", {})\n}}\n}}\n",
        Type::Record(record.id).rust_type(),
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
        .map(|ValidatedParameter { id, kind, mark }| {
            let borrow = match mark {
                Some(Mark::Change) => "&mut ",
                Some(Mark::Give) => "",
                None if is_compound(*kind) => "&",
                None => "",
            };
            format!("_binding_{}: {borrow}{}", id.0, kind.rust_type())
        })
        .collect();
    parameters.push(String::from("_depth: usize"));
    let result = function.result.rust_type();
    let outcome = match function.failure {
        Some(failure) => format!("Result<{result}, {}>", Type::Record(failure).rust_type()),
        None => result,
    };
    rust.push_str(&format!(
        "\nfn _function_{id}({}) -> Result<{outcome}, _NgblError> {{\n",
        parameters.join(", ")
    ));
    statements(rust, &function.body, bindings);
    rust.push_str("}\n");
}

fn arguments(rust: &mut String, reads: &[Argument]) {
    let expected = reads.iter().map(|read| read.number).max().unwrap_or(0);
    rust.push_str("const _READS: &[_NgblArgument] = &[\n");
    for read in reads {
        rust.push_str(&format!(
            "_NgblArgument {{ number: {}, name: {:?}, line: {}, column: {} }},\n",
            read.number, read.name, read.position.line, read.position.column
        ));
    }
    rust.push_str(&format!(
        "];\nlet _args = _ngbl_arguments(_READS, {expected})?;\n"
    ));
}

pub(crate) fn generate(program: &ValidatedProgram) -> String {
    let mut bindings = Bindings {
        updated: HashSet::new(),
        parameters: HashSet::new(),
        lent_for_changing: HashSet::new(),
    };
    collect_updates(&program.statements, &mut bindings.updated);
    for function in &program.functions {
        collect_updates(&function.body, &mut bindings.updated);
        for parameter in &function.parameters {
            match parameter.mark {
                Some(Mark::Give) => continue,
                Some(Mark::Change) => {
                    bindings.lent_for_changing.insert(parameter.id);
                }
                None => {}
            }
            bindings.parameters.insert(parameter.id);
        }
    }
    let mut helpers = [PRELUDE, INPUTS, FILE_INPUT].concat();
    let mut rust = String::new();
    for declared in &program.records {
        record(&mut rust, declared);
        record_display(&mut helpers, declared);
    }
    for validated in &program.functions {
        function(&mut rust, validated, &bindings);
    }
    rust.push_str(PROGRAM_START);
    arguments(&mut rust, &program.arguments);
    statements(&mut rust, &program.statements, &bindings);
    rust.push_str(ENTRY_POINT);
    prelude::required(&helpers, &rust) + &rust
}
