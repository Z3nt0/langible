use super::{
    Binding, BindingId, Holder, Type, TypedExpression, ValidatedStatement, Validator, Value,
};
use crate::ast::{BindingKind, Expression, ExpressionKind, Mark, Name, Place, RecordUse};
use crate::{Diagnostic, Position};

#[inline(never)]
pub(super) fn require_no_look(value: &Expression) -> Result<(), Diagnostic> {
    match value.kind {
        ExpressionKind::Look(_) => Err(Diagnostic::syntax(
            value.position,
            "a view cannot be stored with 'set'; declare it with 'let'",
        )),
        _ => Ok(()),
    }
}

impl Validator {
    pub(super) fn is_resource(&self, kind: Type) -> bool {
        match kind {
            Type::Record(id) => self.record(id).resource,
            Type::Text | Type::Integer | Type::Boolean | Type::List(_) | Type::Dictionary(..) => {
                false
            }
        }
    }

    fn name_of(&self, BindingId(id): BindingId) -> &str {
        &self.names[id].text
    }

    fn named_resource(&self, value: &TypedExpression) -> Option<(&str, Holder)> {
        let Value::Binding(id) = value.value else {
            return None;
        };
        if !self.is_resource(value.kind) {
            return None;
        }
        let name = self.name_of(id);
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
            .map(|binding| (name, binding.holder))
    }

    fn with_article(&self, kind: Type) -> String {
        let label = self.label(kind);
        let article = match label.as_bytes().first().map(u8::to_ascii_lowercase) {
            Some(b'a' | b'e' | b'i' | b'o' | b'u') => "an",
            _ => "a",
        };
        format!("{article} {label}")
    }

    #[inline(never)]
    pub(super) fn require_resource(
        &self,
        word: &str,
        kind: Type,
        position: Position,
    ) -> Result<(), Diagnostic> {
        if self.is_resource(kind) {
            return Ok(());
        }
        let removed = if word == "release" {
            String::from("this line")
        } else {
            format!("'{word}'")
        };
        Err(Diagnostic::syntax(
            position,
            format!(
                "'{word}' is only for resources; {} is copied, so remove {removed}",
                self.with_article(kind)
            ),
        ))
    }

    fn only_lent(&self, action: &str, name: &str, kind: Type) -> String {
        format!(
            "cannot {action} '{name}'; it was only lent to this function, so declare the parameter as 'give {name}: {}'",
            self.spelling(kind)
        )
    }

    #[inline(never)]
    pub(super) fn require_owned(
        &self,
        action: &str,
        word: &str,
        binding: Binding,
        name: &Name,
    ) -> Result<(), Diagnostic> {
        let message = match binding.holder {
            Holder::Name => return Ok(()),
            Holder::LentForLooking | Holder::LentForChanging => {
                self.only_lent(action, &name.text, binding.kind)
            }
            Holder::View { owner, .. } => self.only_looks(action, word, &name.text, owner),
        };
        Err(Diagnostic::syntax(name.position, message))
    }

    fn only_looks(&self, action: &str, word: &str, view: &str, owner: BindingId) -> String {
        let owner = self.name_of(owner);
        format!("cannot {action} '{view}'; it only looks at '{owner}', so write '{word} {owner}'")
    }

    #[inline(never)]
    pub(super) fn unchangeable_view(
        &self,
        view: &str,
        owner: BindingId,
        position: Position,
    ) -> Diagnostic {
        let owner = self.name_of(owner);
        Diagnostic::syntax(
            position,
            format!(
                "cannot change '{view}'; it only looks at '{owner}', so change '{owner}' instead"
            ),
        )
    }

    pub(super) fn require_no_view(&self, binding: Binding, name: &Name) -> Result<(), Diagnostic> {
        match binding.holder {
            Holder::View { owner, .. } => {
                Err(self.unchangeable_view(&name.text, owner, name.position))
            }
            Holder::Name | Holder::LentForLooking | Holder::LentForChanging => Ok(()),
        }
    }

    #[inline(never)]
    pub(super) fn missing_mark(
        &self,
        function: &str,
        mark: Mark,
        id: BindingId,
        value: &TypedExpression,
    ) -> Diagnostic {
        let name = self.name_of(id);
        match (mark, self.named_resource(value)) {
            (Mark::Change, Some((_, Holder::View { owner, .. }))) => {
                self.unchangeable_view(name, owner, value.position)
            }
            (Mark::Give, Some((_, Holder::View { owner, .. }))) => Diagnostic::syntax(
                value.position,
                self.only_looks("give away", "give", name, owner),
            ),
            (Mark::Change | Mark::Give, _) => mark.wanted_by(function, name, value.position),
        }
    }

    #[inline(never)]
    pub(super) fn handed_value(
        &mut self,
        value: Expression,
    ) -> Result<TypedExpression, Diagnostic> {
        match value.kind {
            ExpressionKind::Marked(Mark::Give, name) => self.given(name, value.position),
            ExpressionKind::Look(name) => self.view(name, value.position),
            _ => self.whole_expression(value),
        }
    }

    fn given(&self, name: Name, position: Position) -> Result<TypedExpression, Diagnostic> {
        let binding = self.lookup(&name)?;
        self.require_resource("give", binding.kind, position)?;
        self.require_owned("give away", "give", binding, &name)?;
        Ok(TypedExpression {
            value: Value::Give(binding.id),
            kind: binding.kind,
            position: name.position,
        })
    }

    fn view(&self, name: Name, position: Position) -> Result<TypedExpression, Diagnostic> {
        let binding = self.lookup(&name)?;
        self.require_resource("look", binding.kind, position)?;
        Ok(TypedExpression {
            value: Value::Look {
                id: binding.id,
                lent: binding.holder != Holder::Name,
            },
            kind: binding.kind,
            position: name.position,
        })
    }

    #[inline(never)]
    pub(super) fn holder_of(
        &self,
        value: &TypedExpression,
        kind: BindingKind,
        name: &Name,
    ) -> Result<Holder, Diagnostic> {
        let Value::Look { id, .. } = value.value else {
            self.require_no_copy(value)?;
            return Ok(Holder::Name);
        };
        if matches!(kind, BindingKind::Variable) {
            return Err(Diagnostic::syntax(
                name.position,
                format!(
                    "a view cannot be updated; declare '{}' with 'let'",
                    name.text
                ),
            ));
        }
        let looked_at = self
            .scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(self.name_of(id)))
            .expect("a view looks at a name in scope");
        Ok(match looked_at.holder {
            view @ Holder::View { .. } => view,
            Holder::Name => Holder::View {
                owner: id,
                lent: false,
            },
            Holder::LentForLooking | Holder::LentForChanging => Holder::View {
                owner: id,
                lent: true,
            },
        })
    }

    #[inline(never)]
    pub(super) fn require_no_copy(&self, value: &TypedExpression) -> Result<(), Diagnostic> {
        let Some((name, holder)) = self.named_resource(value) else {
            return Ok(());
        };
        let message = match holder {
            Holder::View { owner, .. } => format!(
                "cannot copy '{name}'; it only looks at '{}', so write 'look {name}'",
                self.name_of(owner)
            ),
            Holder::Name | Holder::LentForLooking | Holder::LentForChanging => format!(
                "cannot copy '{name}'; {} has one owner, so write 'give {name}' to hand it over or 'look {name}' to look at it",
                self.with_article(value.kind)
            ),
        };
        Err(Diagnostic::syntax(value.position, message))
    }

    #[inline(never)]
    pub(super) fn require_new_fallback(&self, value: &TypedExpression) -> Result<(), Diagnostic> {
        let Some((name, _)) = self.named_resource(value) else {
            return Ok(());
        };
        Err(Diagnostic::syntax(
            value.position,
            format!("a fallback cannot hand over '{name}'; use a 'try' block instead"),
        ))
    }

    #[inline(never)]
    pub(super) fn require_returnable(&self, value: &TypedExpression) -> Result<(), Diagnostic> {
        let Some((name, holder)) = self.named_resource(value) else {
            return Ok(());
        };
        let kind = value.kind;
        let message = match holder {
            Holder::Name => return Ok(()),
            Holder::LentForLooking | Holder::LentForChanging => {
                self.only_lent("return", name, kind)
            }
            Holder::View { owner, lent } => {
                let owner = self.name_of(owner);
                let advice = if lent {
                    format!(
                        "so declare the parameter as 'give {owner}: {}' and return '{owner}'",
                        self.spelling(kind)
                    )
                } else {
                    format!(
                        "which is released when this function ends, so return '{owner}' instead"
                    )
                };
                format!("cannot return '{name}'; it only looks at '{owner}', {advice}")
            }
        };
        Err(Diagnostic::syntax(value.position, message))
    }

    fn misplaced_resource(&self, kind: Type, place: Place, position: Position) -> Diagnostic {
        let resource = self.with_article(kind);
        let name = self.spelling(kind);
        let message = match place {
            Place::List => {
                format!("a list cannot hold {resource}; keep each {name} in its own name")
            }
            Place::Dictionary => {
                format!("a dictionary cannot hold {resource}; keep each {name} in its own name")
            }
            Place::Failure => {
                format!("cannot fail with {resource}; a failure is copied, so use a plain record")
            }
        };
        Diagnostic::syntax(position, message)
    }

    #[inline(never)]
    pub(super) fn require_placeable(
        &self,
        value: &TypedExpression,
        place: Place,
    ) -> Result<(), Diagnostic> {
        if self.is_resource(value.kind) {
            return Err(self.misplaced_resource(value.kind, place, value.position));
        }
        Ok(())
    }

    pub(super) fn check_record_uses(&self, uses: &[RecordUse]) -> Result<(), Diagnostic> {
        let misplaced = uses
            .iter()
            .find(|used| self.is_resource(Type::Record(used.record)));
        let Some(&RecordUse {
            record,
            place,
            position,
        }) = misplaced
        else {
            return Ok(());
        };
        let kind = Type::Record(record);
        Err(match place {
            Place::List | Place::Dictionary => self.misplaced_resource(kind, place, position),
            Place::Failure => Diagnostic::syntax(
                position,
                format!(
                    "a function cannot fail with {}; a failure is copied, so use a plain record",
                    self.with_article(kind)
                ),
            ),
        })
    }

    #[inline(never)]
    pub(super) fn release_statement(&self, name: Name) -> Result<ValidatedStatement, Diagnostic> {
        let binding = self.lookup(&name)?;
        self.require_resource("release", binding.kind, name.position)?;
        self.require_owned("release", "release", binding, &name)?;
        Ok(ValidatedStatement::Release {
            id: binding.id,
            position: name.position,
        })
    }
}
