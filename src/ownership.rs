mod flow;
mod invariants;
mod ir;
mod lower;
#[cfg(test)]
mod tests;

use crate::Diagnostic;
use crate::ast::{Record, RecordId, Type};
use crate::validate::{DeclaredName, ValidatedFunction, ValidatedStatement};
use flow::Problem;

#[derive(Clone, Copy)]
pub(crate) struct Declared<'a> {
    pub names: &'a [DeclaredName],
    pub records: &'a [Record],
}

impl Declared<'_> {
    fn is_resource(self, kind: Type) -> bool {
        match kind {
            Type::Record(RecordId(id)) => self.records[id as usize].resource,
            Type::Text | Type::Integer | Type::Boolean | Type::List(_) | Type::Dictionary(..) => {
                false
            }
        }
    }
}

pub(crate) fn check(
    declared: Declared<'_>,
    functions: &[ValidatedFunction],
    statements: &[ValidatedStatement],
) -> Result<(), Diagnostic> {
    let has_resources = declared.records.iter().any(|record| record.resource);
    if !has_resources && !cfg!(debug_assertions) {
        return Ok(());
    }
    let bodies = functions
        .iter()
        .map(|function| (function.parameters.as_slice(), function.body.as_slice()))
        .chain([([].as_slice(), statements)]);
    let mut first: Option<Problem> = None;
    for (parameters, statements) in bodies {
        let body = lower::lower(declared, parameters, statements);
        if cfg!(debug_assertions) {
            invariants::require_values(declared, &body);
            invariants::require_releases(&body);
        }
        if has_resources {
            first = first
                .into_iter()
                .chain(flow::first_problem(declared, &body))
                .min_by_key(Problem::place);
        }
    }
    first.map_or(Ok(()), |problem| Err(problem.into_diagnostic()))
}
