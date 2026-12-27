use super::{TypedExpression, TypedHandler, TypedStage, Value};
use crate::ast::Update;

impl TypedExpression {
    pub fn operands(&self) -> Vec<&TypedExpression> {
        match &self.value {
            Value::Text(_)
            | Value::Integer(_)
            | Value::Boolean(_)
            | Value::Binding(_)
            | Value::Change { .. }
            | Value::Give(_)
            | Value::Look { .. } => Vec::new(),
            Value::List(items)
            | Value::Call {
                arguments: items, ..
            } => items.iter().collect(),
            Value::ListLength(source)
            | Value::EndItem { source, .. }
            | Value::RemoveEnd { source, .. }
            | Value::Negate(source)
            | Value::Not(source)
            | Value::Field { source, .. } => vec![source],
            Value::ListItem { index, source } => vec![index, source],
            Value::Append { source, value } => vec![source, value],
            Value::Dictionary(entries) => entries
                .iter()
                .flat_map(|(key, value)| [key, value])
                .collect(),
            Value::Lookup {
                key,
                source,
                fallback,
            } => vec![key, source, fallback],
            Value::HasKey { source, key } => vec![source, key],
            Value::Update {
                source,
                key,
                operation,
            } => match operation {
                Update::Add(value) | Update::Change(value) => vec![source, key, value],
                Update::Remove => vec![source, key],
            },
            Value::Binary { left, right, .. } => vec![left, right],
            Value::Try(attempt) => {
                let mut operands: Vec<_> = attempt.call.arguments.iter().collect();
                if let TypedHandler::Fallback(fallback) = &attempt.handler {
                    operands.push(fallback);
                }
                operands
            }
            Value::Record(values) => values.iter().map(|(_, value)| value).collect(),
            Value::Collection { source, stages, .. } => {
                let mut operands = vec![source.as_ref()];
                operands.extend(stages.iter().filter_map(|stage| match stage {
                    TypedStage::Keep(value) | TypedStage::Transform(value) => Some(value),
                    TypedStage::Take { count, .. } => Some(count),
                    TypedStage::Sort => None,
                }));
                operands
            }
        }
    }
}
