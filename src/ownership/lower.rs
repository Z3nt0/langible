use std::collections::HashMap;

use super::Declared;
use super::ir::{
    Block, BlockId, Body, Local, LocalId, Open, OpenId, Operation, OperationKind, Release, Role,
    Terminator,
};
use crate::Position;
use crate::ast::{BinaryOperator, Mark, Update};
use crate::validate::{
    BindingId, FailureExit, FieldId, TypedCall, TypedExpression, TypedHandler, TypedStage,
    TypedTry, ValidatedBranch, ValidatedParameter, ValidatedStatement, ValidatedTry, Value,
};

struct Lowering<'a> {
    declared: Declared<'a>,
    body: Body,
    current: BlockId,
    locals: HashMap<BindingId, LocalId>,
    open: Option<OpenId>,
    viewed: Vec<(LocalId, Position)>,
}

fn can_stop(value: &Value) -> bool {
    match value {
        Value::Negate(_)
        | Value::ListLength(_)
        | Value::ListItem { .. }
        | Value::EndItem { .. }
        | Value::RemoveEnd { .. }
        | Value::Update { .. }
        | Value::Call { .. } => true,
        Value::Binary { operator, .. } => match operator {
            BinaryOperator::Add
            | BinaryOperator::Subtract
            | BinaryOperator::Multiply
            | BinaryOperator::Divide
            | BinaryOperator::Remainder => true,
            BinaryOperator::Equal
            | BinaryOperator::NotEqual
            | BinaryOperator::Less
            | BinaryOperator::LessEqual
            | BinaryOperator::Greater
            | BinaryOperator::GreaterEqual
            | BinaryOperator::And
            | BinaryOperator::Or => false,
        },
        Value::Text(_)
        | Value::Integer(_)
        | Value::Boolean(_)
        | Value::Binding(_)
        | Value::Change { .. }
        | Value::Give(_)
        | Value::Look { .. }
        | Value::List(_)
        | Value::Append { .. }
        | Value::Dictionary(_)
        | Value::Lookup { .. }
        | Value::HasKey { .. }
        | Value::Not(_)
        | Value::Try(_)
        | Value::Record(_)
        | Value::Field { .. }
        | Value::Collection { .. } => false,
    }
}

fn is_stored_in(source: &TypedExpression, id: BindingId, field: Option<FieldId>) -> bool {
    match (&source.value, field) {
        (Value::Binding(source), None) => *source == id,
        (
            Value::Field {
                source,
                field: read,
            },
            Some(field),
        ) => *read == field && is_stored_in(source, id, None),
        _ => false,
    }
}

impl Lowering<'_> {
    fn block(&mut self) -> BlockId {
        self.body.blocks.push(Block {
            operations: Vec::new(),
            terminator: Terminator::Return,
        });
        BlockId(self.body.blocks.len() - 1)
    }

    fn push(&mut self, kind: OperationKind, position: Position) {
        self.body.blocks[self.current.0]
            .operations
            .push(Operation { kind, position });
    }

    fn end(&mut self, terminator: Terminator, next: BlockId) {
        self.body.blocks[self.current.0].terminator = terminator;
        self.current = next;
    }

    fn leave(&mut self, terminator: Terminator) {
        let unreached = self.block();
        self.end(terminator, unreached);
    }

    fn local(&self, id: BindingId) -> LocalId {
        *self
            .locals
            .get(&id)
            .expect("a name is declared before it is used")
    }

    fn new_local(&mut self, binding: Option<BindingId>, role: Role) -> LocalId {
        self.body.locals.push(Local {
            binding,
            role,
            block: self.current,
        });
        LocalId(self.body.locals.len() - 1)
    }

    fn named_local(&mut self, id: BindingId, role: Role) -> LocalId {
        let local = self.new_local(Some(id), role);
        self.locals.insert(id, local);
        local
    }

    fn position_of(&self, id: BindingId) -> Position {
        self.declared.names[id.0].position
    }

    fn declare_as(&mut self, id: BindingId, role: Role) {
        let local = self.named_local(id, role);
        self.push(OperationKind::Declare(local), self.position_of(id));
    }

    fn declare(&mut self, id: BindingId) {
        self.declare_as(id, Role::Copied);
    }

    fn hold(&mut self, local: LocalId) {
        self.body.open.push(Open {
            local,
            outer: self.open,
        });
        self.open = Some(OpenId(self.body.open.len() - 1));
    }

    fn name_resource(&mut self, id: BindingId, from: LocalId) -> LocalId {
        let to = self.named_local(id, Role::Owner);
        self.push(OperationKind::Move { from, to }, self.position_of(id));
        to
    }

    fn unnamed(&mut self, position: Position) -> LocalId {
        let local = self.new_local(None, Role::Unnamed);
        self.push(OperationKind::Make(local), position);
        self.hold(local);
        local
    }

    fn release_since(
        &mut self,
        outer: Option<OpenId>,
        except: Option<LocalId>,
        position: Position,
    ) {
        let mut open = self.open;
        while open != outer {
            let Some(OpenId(resource)) = open else {
                break;
            };
            let Open { local, outer } = self.body.open[resource];
            if Some(local) != except {
                self.push(OperationKind::Release(local, Release::Finished), position);
            }
            open = outer;
        }
    }

    fn close(&mut self, outer: Option<OpenId>, except: Option<LocalId>, position: Position) {
        self.release_since(outer, except, position);
        self.open = outer;
        if let Some(result) = except {
            self.hold(result);
        }
    }

    fn finish_views(&mut self) {
        for (view, position) in std::mem::take(&mut self.viewed) {
            self.push(OperationKind::Read(view), position);
        }
    }

    fn part(&mut self, expression: &TypedExpression) {
        let outer = self.open;
        self.value(expression);
        self.close(outer, None, expression.position);
    }

    fn whole(&mut self, expression: &TypedExpression) {
        self.part(expression);
        self.finish_views();
    }

    fn check(&mut self, position: Position) {
        self.push(OperationKind::Check(self.open), position);
    }

    fn value(&mut self, expression: &TypedExpression) -> Option<LocalId> {
        match &expression.value {
            Value::Binding(id) | Value::Look { id, .. } => self.read(*id, expression.position),
            Value::Change { id, .. } => self.change(*id, expression.position),
            Value::Give(id) => return Some(self.give(*id, expression.position)),
            Value::Binary {
                left,
                operator: BinaryOperator::And | BinaryOperator::Or,
                right,
            } => self.short_circuit(left, right),
            Value::Lookup {
                key,
                source,
                fallback,
            } => self.lookup(key, source, fallback),
            Value::Dictionary(entries) => self.dictionary(entries),
            Value::Update {
                source,
                key,
                operation,
            } => self.dictionary_update(source, key, operation, expression.position),
            Value::Append { source, value } => self.list_append(source, value),
            Value::RemoveEnd { source, .. } => self.list_removal(source, expression.position),
            Value::Call {
                function,
                arguments,
            } => return self.call(&function.marks, arguments, expression),
            Value::Record(_) => return self.record(expression),
            Value::Try(attempt) => return self.attempt(attempt, expression),
            Value::Collection {
                item,
                source,
                stages,
            } => self.collection(*item, source, stages),
            _ => self.operands(expression),
        }
        None
    }

    #[inline(never)]
    fn read(&mut self, id: BindingId, position: Position) {
        let local = self.local(id);
        self.push(OperationKind::Read(local), position);
        if let Role::View { .. } = self.body.locals[local.0].role {
            self.viewed.push((local, position));
        }
    }

    #[inline(never)]
    fn change(&mut self, id: BindingId, position: Position) {
        self.push(OperationKind::Change(self.local(id)), position);
    }

    #[inline(never)]
    fn give(&mut self, id: BindingId, position: Position) -> LocalId {
        let from = self.local(id);
        let to = self.new_local(None, Role::Unnamed);
        self.push(OperationKind::Move { from, to }, position);
        self.hold(to);
        to
    }

    #[inline(never)]
    fn operands(&mut self, expression: &TypedExpression) {
        for operand in expression.operands() {
            self.value(operand);
        }
        if can_stop(&expression.value) {
            self.check(expression.position);
        }
    }

    #[inline(never)]
    fn record(&mut self, expression: &TypedExpression) -> Option<LocalId> {
        self.operands(expression);
        self.result(expression)
    }

    fn result(&mut self, expression: &TypedExpression) -> Option<LocalId> {
        self.declared
            .is_resource(expression.kind)
            .then(|| self.unnamed(expression.position))
    }

    #[inline(never)]
    fn dictionary(&mut self, entries: &[(TypedExpression, TypedExpression)]) {
        for (key, value) in entries {
            let outer = self.open;
            self.value(key);
            self.value(value);
            self.check(key.position);
            self.close(outer, None, key.position);
        }
    }

    #[inline(never)]
    fn dictionary_update(
        &mut self,
        source: &TypedExpression,
        key: &TypedExpression,
        operation: &Update<TypedExpression>,
        position: Position,
    ) {
        self.part(source);
        let outer = self.open;
        self.value(key);
        match operation {
            Update::Add(value) | Update::Change(value) => {
                self.value(value);
            }
            Update::Remove => {}
        }
        self.check(position);
        self.close(outer, None, position);
    }

    #[inline(never)]
    fn list_append(&mut self, source: &TypedExpression, value: &TypedExpression) {
        self.part(source);
        self.part(value);
    }

    #[inline(never)]
    fn list_removal(&mut self, source: &TypedExpression, position: Position) {
        self.part(source);
        self.check(position);
    }

    #[inline(never)]
    fn short_circuit(&mut self, left: &TypedExpression, right: &TypedExpression) {
        self.value(left);
        let evaluated = self.block();
        let joined = self.block();
        self.end(Terminator::Branch(evaluated, joined), evaluated);
        self.part(right);
        self.end(Terminator::Jump(joined), joined);
    }

    #[inline(never)]
    fn lookup(
        &mut self,
        key: &TypedExpression,
        source: &TypedExpression,
        fallback: &TypedExpression,
    ) {
        self.value(key);
        self.value(source);
        let missed = self.block();
        let joined = self.block();
        self.end(Terminator::Branch(missed, joined), missed);
        self.part(fallback);
        self.end(Terminator::Jump(joined), joined);
    }

    fn invoke(
        &mut self,
        marks: &[Option<Mark>],
        arguments: &[TypedExpression],
        position: Position,
    ) {
        let mut given = Vec::new();
        for (argument, mark) in arguments.iter().zip(marks) {
            let value = self.value(argument);
            if *mark == Some(Mark::Give) {
                given.extend(value);
            }
        }
        for resource in given {
            self.push(OperationKind::HandOver(resource), position);
        }
        self.check(position);
    }

    #[inline(never)]
    fn call(
        &mut self,
        marks: &[Option<Mark>],
        arguments: &[TypedExpression],
        expression: &TypedExpression,
    ) -> Option<LocalId> {
        self.invoke(marks, arguments, expression.position);
        self.result(expression)
    }

    fn try_call(&mut self, call: &TypedCall) {
        self.invoke(&call.function.marks, &call.arguments, call.position);
    }

    #[inline(never)]
    fn attempt(
        &mut self,
        TypedTry { call, handler }: &TypedTry,
        expression: &TypedExpression,
    ) -> Option<LocalId> {
        self.try_call(call);
        let result = self
            .declared
            .is_resource(expression.kind)
            .then(|| self.new_local(None, Role::Unnamed));
        let succeeded = self.block();
        let failed = self.block();
        let joined = self.block();
        self.end(Terminator::Branch(succeeded, failed), succeeded);
        if let Some(result) = result {
            self.push(OperationKind::Make(result), expression.position);
        }
        self.end(Terminator::Jump(joined), failed);
        match handler {
            TypedHandler::Fallback(fallback) => {
                self.fallback(fallback, result);
                self.end(Terminator::Jump(joined), joined);
            }
            TypedHandler::PassOn(FailureExit::Function | FailureExit::Program(_)) => {
                self.release_since(None, None, expression.position);
                self.end(Terminator::Fail, joined);
            }
        }
        if let Some(result) = result {
            self.hold(result);
        }
        result
    }

    #[inline(never)]
    fn fallback(&mut self, fallback: &TypedExpression, result: Option<LocalId>) {
        let outer = self.open;
        let value = self.value(fallback);
        if let (Some(from), Some(to)) = (value, result) {
            self.push(OperationKind::Move { from, to }, fallback.position);
        }
        self.close(outer, None, fallback.position);
    }

    #[inline(never)]
    fn collection(&mut self, item: BindingId, source: &TypedExpression, stages: &[TypedStage]) {
        self.part(source);
        for stage in stages {
            match stage {
                TypedStage::Keep(value) | TypedStage::Transform(value) => {
                    let after = self.open_loop();
                    self.declare(item);
                    self.part(value);
                    self.close_loop(after);
                }
                TypedStage::Take { count, position } => {
                    self.part(count);
                    self.check(*position);
                }
                TypedStage::Sort => {}
            }
        }
    }
}

struct Loop {
    round: BlockId,
    after: BlockId,
}

impl Lowering<'_> {
    fn start_rounds(&mut self) -> BlockId {
        let round = self.block();
        self.end(Terminator::Jump(round), round);
        round
    }

    fn enter_body(&mut self, round: BlockId) -> Loop {
        let body = self.block();
        let after = self.block();
        self.end(Terminator::Branch(body, after), body);
        Loop { round, after }
    }

    fn open_loop(&mut self) -> Loop {
        let round = self.start_rounds();
        self.enter_body(round)
    }

    fn close_loop(&mut self, Loop { round, after }: Loop) {
        self.end(Terminator::Jump(round), after);
    }

    fn parameter(&mut self, ValidatedParameter { id, kind, mark }: &ValidatedParameter) {
        let role = match mark {
            Some(Mark::Give) => Role::Owner,
            Some(Mark::Change) | None if self.declared.is_resource(*kind) => Role::Lent,
            Some(Mark::Change) | None => Role::Copied,
        };
        self.declare_as(*id, role);
        if role == Role::Owner {
            self.hold(self.local(*id));
        }
    }

    fn statements(&mut self, statements: &[ValidatedStatement]) {
        for statement in statements {
            self.statement(statement);
        }
    }

    fn body(&mut self, statements: &[ValidatedStatement]) {
        let outer = self.open;
        self.statements(statements);
        let position = self.last_position();
        self.close(outer, None, position);
    }

    fn last_position(&self) -> Position {
        self.body
            .blocks
            .iter()
            .rev()
            .find_map(|block| block.operations.last())
            .map_or(Position { line: 1, column: 1 }, |operation| {
                operation.position
            })
    }

    fn statement(&mut self, statement: &ValidatedStatement) {
        match statement {
            ValidatedStatement::ReadArgument { id, .. } => {
                self.check(self.position_of(*id));
                self.declare(*id);
            }
            ValidatedStatement::ReadFile { id, path, position } => {
                self.read_file(*id, path, *position);
            }
            ValidatedStatement::Declare { id, value } => self.declaration(*id, value),
            ValidatedStatement::Set {
                id,
                position,
                value,
            } => self.assignment(*id, *position, value),
            ValidatedStatement::SetField {
                id,
                position,
                field,
                value,
            } => self.field_assignment(*id, *field, *position, value),
            ValidatedStatement::Show(value) => self.show(value),
            ValidatedStatement::If {
                branches,
                else_body,
            } => self.if_chain(branches, else_body.as_deref()),
            ValidatedStatement::While { condition, body } => self.while_loop(condition, body),
            ValidatedStatement::Repeat { count, body } => self.repeat_loop(count, body),
            ValidatedStatement::ForEach {
                item,
                value,
                source,
                body,
            } => self.for_loop(*item, *value, source, body),
            ValidatedStatement::Try(block) => self.try_block(block),
            ValidatedStatement::Return { value, .. } => self.return_value(value),
            ValidatedStatement::Fail { value, .. } => self.fail(value),
            ValidatedStatement::Release { id, position } => self.push(
                OperationKind::Release(self.local(*id), Release::Asked),
                *position,
            ),
        }
    }

    #[inline(never)]
    fn declaration(&mut self, id: BindingId, value: &TypedExpression) {
        let outer = self.open;
        let made = self.value(value);
        let named = made.map(|resource| self.name_resource(id, resource));
        if let Value::Look { id: looked_at, .. } = value.value {
            let looked_at = self.local(looked_at);
            let owner = match self.body.locals[looked_at.0].role {
                Role::View { owner } => owner,
                Role::Copied | Role::Owner | Role::Lent | Role::Unnamed => looked_at,
            };
            self.declare_as(id, Role::View { owner });
        } else if named.is_none() {
            self.declare(id);
        }
        self.finish_views();
        self.close(outer, named, value.position);
    }

    fn stored(
        &mut self,
        id: BindingId,
        field: Option<FieldId>,
        value: &TypedExpression,
    ) -> Option<LocalId> {
        match &value.value {
            Value::Update {
                source,
                key,
                operation,
            } if is_stored_in(source, id, field) => {
                self.part(source);
                self.part(key);
                match operation {
                    Update::Add(added) | Update::Change(added) => self.part(added),
                    Update::Remove => {}
                }
                self.check(value.position);
                None
            }
            _ => self.value(value),
        }
    }

    #[inline(never)]
    fn assignment(&mut self, id: BindingId, position: Position, value: &TypedExpression) {
        let outer = self.open;
        let to = self.local(id);
        match self.stored(id, None, value) {
            Some(from) => {
                self.push(OperationKind::Release(to, Release::Replaced), position);
                self.push(OperationKind::Move { from, to }, position);
            }
            None => self.push(OperationKind::Assign(to), position),
        }
        self.finish_views();
        self.close(outer, None, position);
    }

    #[inline(never)]
    fn field_assignment(
        &mut self,
        id: BindingId,
        field: FieldId,
        position: Position,
        value: &TypedExpression,
    ) {
        let outer = self.open;
        self.stored(id, Some(field), value);
        self.change(id, position);
        self.finish_views();
        self.close(outer, None, position);
    }

    #[inline(never)]
    fn show(&mut self, value: &TypedExpression) {
        let outer = self.open;
        self.value(value);
        self.check(value.position);
        self.finish_views();
        self.close(outer, None, value.position);
    }

    #[inline(never)]
    fn return_value(&mut self, value: &TypedExpression) {
        let outer = self.open;
        let mut result = self.value(value);
        if let Value::Binding(id) = value.value
            && self.declared.is_resource(value.kind)
        {
            result = Some(self.give(id, value.position));
        }
        self.finish_views();
        self.release_since(None, result, value.position);
        self.open = outer;
        self.leave(Terminator::Return);
    }

    #[inline(never)]
    fn fail(&mut self, value: &TypedExpression) {
        let outer = self.open;
        self.value(value);
        self.finish_views();
        self.release_since(None, None, value.position);
        self.open = outer;
        self.leave(Terminator::Fail);
    }

    #[inline(never)]
    fn read_file(&mut self, id: BindingId, path: &TypedExpression, position: Position) {
        let outer = self.open;
        self.value(path);
        self.check(position);
        self.declare(id);
        self.finish_views();
        self.close(outer, None, position);
    }

    #[inline(never)]
    fn if_chain(&mut self, branches: &[ValidatedBranch], else_body: Option<&[ValidatedStatement]>) {
        let mut ends = Vec::with_capacity(branches.len() + 1);
        for ValidatedBranch { condition, body } in branches {
            self.whole(condition);
            let chosen = self.block();
            let next = self.block();
            self.end(Terminator::Branch(chosen, next), chosen);
            self.body(body);
            ends.push(self.current);
            self.current = next;
        }
        self.body(else_body.unwrap_or_default());
        ends.push(self.current);
        let joined = self.block();
        for end in ends {
            self.current = end;
            self.end(Terminator::Jump(joined), joined);
        }
    }

    #[inline(never)]
    fn while_loop(&mut self, condition: &TypedExpression, body: &[ValidatedStatement]) {
        let round = self.start_rounds();
        self.whole(condition);
        let open = self.enter_body(round);
        self.body(body);
        self.close_loop(open);
    }

    #[inline(never)]
    fn repeat_loop(&mut self, count: &TypedExpression, body: &[ValidatedStatement]) {
        self.whole(count);
        self.check(count.position);
        let open = self.open_loop();
        self.body(body);
        self.close_loop(open);
    }

    #[inline(never)]
    fn for_loop(
        &mut self,
        item: BindingId,
        value: Option<BindingId>,
        source: &TypedExpression,
        body: &[ValidatedStatement],
    ) {
        self.whole(source);
        let open = self.open_loop();
        self.declare(item);
        if let Some(value) = value {
            self.declare(value);
        }
        self.body(body);
        self.close_loop(open);
    }

    #[inline(never)]
    fn try_block(&mut self, block: &ValidatedTry) {
        let outer = self.open;
        self.try_call(&block.call);
        self.finish_views();
        self.close(outer, None, block.call.position);
        let succeeded = self.block();
        let failed = self.block();
        let joined = self.block();
        self.end(Terminator::Branch(succeeded, failed), succeeded);
        self.success(block);
        self.end(Terminator::Jump(joined), failed);
        if let Some(problem) = block.problem {
            self.declare(problem);
        }
        self.body(&block.failure);
        self.end(Terminator::Jump(joined), joined);
    }

    fn success(&mut self, block: &ValidatedTry) {
        let outer = self.open;
        if self
            .declared
            .is_resource(self.declared.names[block.value.0].kind)
        {
            let made = self.unnamed(block.call.position);
            let named = self.name_resource(block.value, made);
            self.close(outer, Some(named), block.call.position);
        } else {
            self.declare(block.value);
        }
        self.statements(&block.success);
        self.close(outer, None, block.call.position);
    }
}

pub(super) fn lower(
    declared: Declared<'_>,
    parameters: &[ValidatedParameter],
    statements: &[ValidatedStatement],
) -> Body {
    let mut lowering = Lowering {
        declared,
        body: Body::new(),
        current: BlockId(0),
        locals: HashMap::new(),
        open: None,
        viewed: Vec::new(),
    };
    lowering.block();
    for parameter in parameters {
        lowering.parameter(parameter);
    }
    lowering.body(statements);
    lowering.close(None, None, Position { line: 1, column: 1 });
    lowering.body
}
