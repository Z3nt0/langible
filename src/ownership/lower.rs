use std::collections::HashMap;

use super::Declared;
use super::ir::{Block, BlockId, Body, Local, LocalId, Operation, OperationKind, Role, Terminator};
use crate::Position;
use crate::ast::BinaryOperator;
use crate::validate::{
    BindingId, FailureExit, TypedCall, TypedExpression, TypedHandler, TypedStage, TypedTry,
    ValidatedBranch, ValidatedParameter, ValidatedStatement, ValidatedTry, Value,
};

struct Lowering<'a> {
    declared: Declared<'a>,
    body: Body,
    current: BlockId,
    locals: HashMap<BindingId, LocalId>,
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

    fn declare(&mut self, id: BindingId) {
        let local = LocalId(self.body.locals.len());
        self.body.locals.push(Local {
            binding: Some(id),
            role: Role::Copied,
            block: self.current,
        });
        self.locals.insert(id, local);
        self.push(
            OperationKind::Declare(local),
            self.declared.names[id.0].position,
        );
    }

    fn values(&mut self, values: &[TypedExpression]) {
        for value in values {
            self.value(value);
        }
    }

    fn value(&mut self, expression: &TypedExpression) {
        match &expression.value {
            Value::Binding(id) => self.read(*id, expression.position),
            Value::Change { id, .. } => self.change(*id, expression.position),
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
            Value::Try(attempt) => self.attempt(attempt),
            Value::Collection {
                item,
                source,
                stages,
            } => self.collection(*item, source, stages),
            _ => self.operands(expression),
        }
    }

    #[inline(never)]
    fn read(&mut self, id: BindingId, position: Position) {
        self.push(OperationKind::Read(self.local(id)), position);
    }

    #[inline(never)]
    fn change(&mut self, id: BindingId, position: Position) {
        self.push(OperationKind::Change(self.local(id)), position);
    }

    #[inline(never)]
    fn operands(&mut self, expression: &TypedExpression) {
        for operand in expression.operands() {
            self.value(operand);
        }
        if can_stop(&expression.value) {
            self.push(OperationKind::Check(None), expression.position);
        }
    }

    #[inline(never)]
    fn dictionary(&mut self, entries: &[(TypedExpression, TypedExpression)]) {
        for (key, value) in entries {
            self.value(key);
            self.value(value);
            self.push(OperationKind::Check(None), key.position);
        }
    }

    #[inline(never)]
    fn short_circuit(&mut self, left: &TypedExpression, right: &TypedExpression) {
        self.value(left);
        let evaluated = self.block();
        let joined = self.block();
        self.end(Terminator::Branch(evaluated, joined), evaluated);
        self.value(right);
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
        self.value(fallback);
        self.end(Terminator::Jump(joined), joined);
    }

    fn call(&mut self, call: &TypedCall) {
        self.values(&call.arguments);
        self.push(OperationKind::Check(None), call.position);
    }

    #[inline(never)]
    fn attempt(&mut self, TypedTry { call, handler }: &TypedTry) {
        self.call(call);
        let succeeded = self.block();
        let failed = self.block();
        let joined = self.block();
        self.end(Terminator::Branch(succeeded, failed), succeeded);
        self.end(Terminator::Jump(joined), failed);
        match handler {
            TypedHandler::Fallback(fallback) => {
                self.value(fallback);
                self.end(Terminator::Jump(joined), joined);
            }
            TypedHandler::PassOn(FailureExit::Function | FailureExit::Program(_)) => {
                self.end(Terminator::Fail, joined);
            }
        }
    }

    #[inline(never)]
    fn collection(&mut self, item: BindingId, source: &TypedExpression, stages: &[TypedStage]) {
        self.value(source);
        for stage in stages {
            match stage {
                TypedStage::Keep(value) | TypedStage::Transform(value) => {
                    let after = self.open_loop();
                    self.declare(item);
                    self.value(value);
                    self.close_loop(after);
                }
                TypedStage::Take { count, position } => {
                    self.value(count);
                    self.push(OperationKind::Check(None), *position);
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

    fn statements(&mut self, statements: &[ValidatedStatement]) {
        for statement in statements {
            self.statement(statement);
        }
    }

    fn statement(&mut self, statement: &ValidatedStatement) {
        match statement {
            ValidatedStatement::ReadArgument { id, .. } => {
                self.push(
                    OperationKind::Check(None),
                    self.declared.names[id.0].position,
                );
                self.declare(*id);
            }
            ValidatedStatement::ReadFile { id, path, position } => {
                self.read_file(*id, path, *position);
            }
            ValidatedStatement::Declare { id, value } => {
                self.value(value);
                self.declare(*id);
            }
            ValidatedStatement::Set {
                id,
                position,
                value,
            } => {
                self.value(value);
                self.push(OperationKind::Assign(self.local(*id)), *position);
            }
            ValidatedStatement::SetField {
                id,
                position,
                value,
                ..
            } => {
                self.value(value);
                self.change(*id, *position);
            }
            ValidatedStatement::Show(value) => {
                self.value(value);
                self.push(OperationKind::Check(None), value.position);
            }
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
            ValidatedStatement::Return { value, .. } => {
                self.value(value);
                self.leave(Terminator::Return);
            }
            ValidatedStatement::Fail { value, .. } => {
                self.value(value);
                self.leave(Terminator::Fail);
            }
        }
    }

    #[inline(never)]
    fn read_file(&mut self, id: BindingId, path: &TypedExpression, position: Position) {
        self.value(path);
        self.push(OperationKind::Check(None), position);
        self.declare(id);
    }

    #[inline(never)]
    fn if_chain(&mut self, branches: &[ValidatedBranch], else_body: Option<&[ValidatedStatement]>) {
        let mut ends = Vec::with_capacity(branches.len() + 1);
        for ValidatedBranch { condition, body } in branches {
            self.value(condition);
            let chosen = self.block();
            let next = self.block();
            self.end(Terminator::Branch(chosen, next), chosen);
            self.statements(body);
            ends.push(self.current);
            self.current = next;
        }
        self.statements(else_body.unwrap_or_default());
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
        self.value(condition);
        let open = self.enter_body(round);
        self.statements(body);
        self.close_loop(open);
    }

    #[inline(never)]
    fn repeat_loop(&mut self, count: &TypedExpression, body: &[ValidatedStatement]) {
        self.value(count);
        self.push(OperationKind::Check(None), count.position);
        let open = self.open_loop();
        self.statements(body);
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
        self.value(source);
        let open = self.open_loop();
        self.declare(item);
        if let Some(value) = value {
            self.declare(value);
        }
        self.statements(body);
        self.close_loop(open);
    }

    #[inline(never)]
    fn try_block(&mut self, block: &ValidatedTry) {
        self.call(&block.call);
        let succeeded = self.block();
        let failed = self.block();
        let joined = self.block();
        self.end(Terminator::Branch(succeeded, failed), succeeded);
        self.declare(block.value);
        self.statements(&block.success);
        self.end(Terminator::Jump(joined), failed);
        if let Some(problem) = block.problem {
            self.declare(problem);
        }
        self.statements(&block.failure);
        self.end(Terminator::Jump(joined), joined);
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
    };
    lowering.block();
    for parameter in parameters {
        lowering.declare(parameter.id);
    }
    lowering.statements(statements);
    lowering.body
}
