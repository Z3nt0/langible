use std::collections::HashSet;

use crate::ast::BinaryOperator;
use crate::validate::{BindingId, Type, TypedExpression, TypedStage, ValidatedStatement, Value};

const PRELUDE: &str = r#"use std::io::{self, Write};
use std::process::ExitCode;

struct _NgblError {
    line: usize,
    column: usize,
    message: &'static str,
}

fn _ngbl_error(line: usize, column: usize, message: &'static str) -> _NgblError {
    _NgblError { line, column, message }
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

fn _ngbl_show_list(output: &mut impl Write, values: &[i64]) -> io::Result<()> {
    write!(output, "[")?;
    for (index, value) in values.iter().enumerate() {
        if index != 0 {
            write!(output, ", ")?;
        }
        write!(output, "{value}")?;
    }
    writeln!(output, "]")
}

fn _ngbl_program(_output: &mut impl Write) -> Result<(), _NgblError> {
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
        Value::Binding(BindingId(id)) => {
            if value.kind == Type::IntegerList {
                format!("_binding_{id}.clone()")
            } else {
                format!("_binding_{id}")
            }
        }
        Value::List(items) => {
            if items.is_empty() {
                String::from("Vec::<i64>::new()")
            } else {
                let items: Vec<_> = items.iter().map(expression).collect();
                format!("vec![{}]", items.join(", "))
            }
        }
        Value::Negate(inner) => format!(
            "_ngbl_checked(({}).checked_neg(), {line}, {column})?",
            expression(inner)
        ),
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
            }
        }
        Value::Collection {
            item,
            source,
            stages,
        } => collection(*item, source, stages),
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
                    "{{\nlet mut _next = Vec::<i64>::new();\nfor _binding_{item} in _items {{\nif {} {{ _next.push(_binding_{item}); }}\n}}\n_items = _next;\n}}\n",
                    expression(condition)
                ));
            }
            TypedStage::Transform(value) => {
                rust.push_str(&format!(
                    "{{\nlet mut _next = Vec::<i64>::new();\nfor _binding_{item} in _items {{\n_next.push({});\n}}\n_items = _next;\n}}\n",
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

fn list_reference(value: &TypedExpression) -> String {
    if let Value::Binding(BindingId(id)) = value.value {
        format!("&_binding_{id}")
    } else {
        format!("&({})", expression(value))
    }
}

pub(crate) fn generate(statements: &[ValidatedStatement]) -> String {
    let updated: HashSet<BindingId> = statements
        .iter()
        .filter_map(|statement| match statement {
            ValidatedStatement::Set { id, .. } => Some(*id),
            ValidatedStatement::Declare { .. } | ValidatedStatement::Show(_) => None,
        })
        .collect();
    let mut rust = String::from(PRELUDE);
    for statement in statements {
        match statement {
            ValidatedStatement::Declare {
                id: BindingId(id),
                value,
            } => {
                let mutable = if updated.contains(&BindingId(*id)) {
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
            ValidatedStatement::Set {
                id: BindingId(id),
                value,
            } => {
                rust.push_str(&format!("_binding_{id} = {};\n", expression(value)));
            }
            ValidatedStatement::Show(value) => {
                let operation = match value.kind {
                    Type::Text | Type::Integer | Type::Boolean => {
                        format!("writeln!(_output, \"{{}}\", {})", expression(value))
                    }
                    Type::IntegerList => {
                        format!("_ngbl_show_list(_output, {})", list_reference(value))
                    }
                };
                rust.push_str(&format!(
                    "{operation}.map_err(|_| _ngbl_error({}, {}, \"could not write output\"))?;\n",
                    value.position.line, value.position.column
                ));
            }
        }
    }
    rust.push_str(ENTRY_POINT);
    rust
}
