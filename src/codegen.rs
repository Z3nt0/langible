use std::collections::HashSet;

use crate::validate::{BindingId, ValidatedStatement, Value};

fn expression(value: &Value) -> String {
    match value {
        Value::Text(text) => format!("{text:?}"),
        Value::Binding(BindingId(id)) => format!("_binding_{id}"),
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
    let shows_output = statements
        .iter()
        .any(|statement| matches!(statement, ValidatedStatement::Show(_)));
    let mut rust = String::from("use std::process::ExitCode;\n");
    if shows_output {
        rust.push_str("use std::io::{self, Write};\n");
    }
    rust.push_str("fn main() -> ExitCode {\n");
    if shows_output {
        rust.push_str("let mut output = io::stdout().lock();\n");
    }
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
                    "let {mutable}_binding_{id} = {};\n",
                    expression(value)
                ));
            }
            ValidatedStatement::Set {
                id: BindingId(id),
                value,
            } => rust.push_str(&format!("_binding_{id} = {};\n", expression(value))),
            ValidatedStatement::Show(value) => rust.push_str(&format!(
                "if writeln!(output, \"{{}}\", {}).is_err() {{ return ExitCode::FAILURE; }}\n",
                expression(value)
            )),
        }
    }
    rust.push_str("ExitCode::SUCCESS\n}\n");
    rust
}
