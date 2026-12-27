use super::{
    Binding, BindingId, Holder, ParameterType, Type, TypedExpression, ValidatedParameter,
    Validator, Value,
};
use crate::ast::{BindingKind, Mark, Name, Parameter};
use crate::{Diagnostic, Position};

impl Validator {
    #[inline(never)]
    pub(super) fn mention(
        &mut self,
        id: BindingId,
        mark: Option<Mark>,
        name: &Name,
    ) -> Result<(), Diagnostic> {
        let Some(earlier) = self.mentions.insert(id, mark) else {
            return Ok(());
        };
        let Some(mark) = earlier.or(mark) else {
            return Ok(());
        };
        let action = match mark {
            Mark::Change => "changed",
            Mark::Give => "given away",
        };
        Err(Diagnostic::syntax(
            name.position,
            format!(
                "'{}' is being {action} here, so it cannot be used again in the same expression; store what you need with 'let' first",
                name.text
            ),
        ))
    }

    #[inline(never)]
    pub(super) fn marked_argument(
        &mut self,
        function: &Name,
        (mark, position): (Mark, Position),
        name: Name,
        parameter: ParameterType,
        values: &mut Vec<TypedExpression>,
    ) -> Result<(), Diagnostic> {
        if self.open_stages > 0 {
            return Err(Diagnostic::syntax(
                position,
                "a collection stage cannot change or give away a value; do it before the 'from' block",
            ));
        }
        let binding = self.lookup(&name)?;
        self.require_mark_fits(mark, binding.kind, position)?;
        let value = TypedExpression {
            value: match mark {
                Mark::Change => Value::Change {
                    id: binding.id,
                    lent: binding.holder == Holder::LentForChanging,
                },
                Mark::Give => Value::Give(binding.id),
            },
            kind: binding.kind,
            position: name.position,
        };
        self.require_type(&value, parameter.kind)?;
        match parameter.mark {
            None => return Err(mark.unwanted_by(&function.text, position)),
            Some(wanted) if wanted != mark => {
                return Err(wanted.wanted_by(&function.text, &name.text, position));
            }
            Some(Mark::Change) => self.require_changeable(binding, &name)?,
            Some(Mark::Give) => self.require_owned("give away", "give", binding, &name)?,
        }
        self.mention(binding.id, Some(mark), &name)?;
        values.push(value);
        Ok(())
    }

    #[inline(never)]
    pub(super) fn unmarked_argument(
        &self,
        function: &Name,
        value: TypedExpression,
        parameter: ParameterType,
        values: &mut Vec<TypedExpression>,
    ) -> Result<(), Diagnostic> {
        self.require_type(&value, parameter.kind)?;
        match (parameter.mark, &value.value) {
            (Some(mark), Value::Binding(id)) => {
                return Err(self.missing_mark(&function.text, mark, *id, &value));
            }
            (Some(Mark::Change), _) => return Err(Mark::Change.needs_name(value.position)),
            (Some(Mark::Give) | None, _) => {}
        }
        values.push(value);
        Ok(())
    }

    fn require_mark_fits(
        &self,
        mark: Mark,
        kind: Type,
        position: Position,
    ) -> Result<(), Diagnostic> {
        match (mark, kind) {
            (Mark::Change, Type::Text | Type::Integer | Type::Boolean) => Err(Diagnostic::syntax(
                position,
                format!(
                    "'change' is not used for {} values; return the new value instead",
                    self.label(kind)
                ),
            )),
            (Mark::Change, Type::List(_) | Type::Dictionary(..) | Type::Record(_)) => Ok(()),
            (Mark::Give, _) => self.require_resource("give", kind, position),
        }
    }

    fn require_changeable(&self, binding: Binding, name: &Name) -> Result<(), Diagnostic> {
        self.require_no_view(binding, name)?;
        let message = match (binding.holder, binding.mutability) {
            (Holder::LentForLooking, _) => format!(
                "cannot change '{0}'; it was only lent for looking, so declare the parameter as 'change {0}: {1}'",
                name.text,
                self.spelling(binding.kind)
            ),
            (Holder::Name | Holder::LentForChanging | Holder::View { .. }, BindingKind::Fixed) => {
                format!(
                    "cannot change immutable binding '{}'; declare it with 'var' or 'Let ... start at' to allow updates",
                    name.text
                )
            }
            (
                Holder::Name | Holder::LentForChanging | Holder::View { .. },
                BindingKind::Variable,
            ) => return Ok(()),
        };
        Err(Diagnostic::syntax(name.position, message))
    }

    pub(super) fn parameter(
        &mut self,
        Parameter { mark, name, kind }: Parameter,
    ) -> Result<ValidatedParameter, Diagnostic> {
        if let Some((mark, position)) = mark {
            self.require_mark_fits(mark, kind, position)?;
        }
        let mark = mark.map(|(mark, _)| mark);
        let (mutability, holder) = match mark {
            None => (BindingKind::Fixed, Holder::LentForLooking),
            Some(Mark::Change) => (BindingKind::Variable, Holder::LentForChanging),
            Some(Mark::Give) => (BindingKind::Fixed, Holder::Name),
        };
        let id = self.declare_held(name, mutability, kind, holder)?;
        Ok(ValidatedParameter { id, kind, mark })
    }
}
