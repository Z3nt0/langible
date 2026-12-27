mod flow;
mod ir;
mod lower;
#[cfg(test)]
mod tests;

use crate::validate::{DeclaredName, ValidatedFunction, ValidatedStatement};

pub(crate) fn check(
    names: &[DeclaredName],
    functions: &[ValidatedFunction],
    statements: &[ValidatedStatement],
) {
    for function in functions {
        let body = lower::lower(names, &function.parameters, &function.body);
        flow::require_values(names, &body);
    }
    flow::require_values(names, &lower::lower(names, &[], statements));
}
