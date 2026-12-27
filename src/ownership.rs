mod flow;
mod ir;
mod lower;
#[cfg(test)]
mod tests;

use crate::ast::Record;
use crate::validate::{DeclaredName, ValidatedFunction, ValidatedStatement};

#[derive(Clone, Copy)]
pub(crate) struct Declared<'a> {
    pub names: &'a [DeclaredName],
    pub records: &'a [Record],
}

pub(crate) fn check(
    declared: Declared<'_>,
    functions: &[ValidatedFunction],
    statements: &[ValidatedStatement],
) {
    for function in functions {
        let body = lower::lower(declared, &function.parameters, &function.body);
        flow::require_values(declared, &body);
    }
    flow::require_values(declared, &lower::lower(declared, &[], statements));
}
