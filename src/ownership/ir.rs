use crate::Position;
use crate::validate::{BindingId, Type};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct BlockId(pub usize);

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct LocalId(pub usize);

pub(super) struct Local {
    pub binding: BindingId,
    pub kind: Type,
}

pub(super) enum OperationKind {
    Declare(LocalId),
    Read(LocalId),
    Change(LocalId),
    Assign(LocalId),
    Check,
}

pub(super) struct Operation {
    pub kind: OperationKind,
    pub position: Position,
}

pub(super) enum Terminator {
    Jump(BlockId),
    Branch(BlockId, BlockId),
    Return,
    Fail,
}

pub(super) struct Block {
    pub operations: Vec<Operation>,
    pub terminator: Terminator,
}

pub(super) struct Body {
    pub locals: Vec<Local>,
    pub blocks: Vec<Block>,
}

impl Body {
    pub fn new() -> Self {
        Self {
            locals: Vec::new(),
            blocks: Vec::new(),
        }
    }
}
