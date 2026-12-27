use crate::Position;
use crate::validate::BindingId;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct BlockId(pub usize);

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct LocalId(pub usize);

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct OpenId(pub usize);

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Role {
    Copied,
    Owner,
    Lent,
    View { owner: LocalId },
    Unnamed,
}

pub(super) struct Local {
    pub binding: Option<BindingId>,
    pub role: Role,
    pub block: BlockId,
}

pub(super) struct Open {
    pub local: LocalId,
    pub outer: Option<OpenId>,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Release {
    Finished,
    Asked,
    Replaced,
}

#[derive(Clone, Copy)]
pub(super) enum OperationKind {
    Declare(LocalId),
    Read(LocalId),
    Change(LocalId),
    Assign(LocalId),
    Make(LocalId),
    Move { from: LocalId, to: LocalId },
    HandOver(LocalId),
    Release(LocalId, Release),
    Check(Option<OpenId>),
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
    pub open: Vec<Open>,
    pub blocks: Vec<Block>,
}

impl Body {
    pub fn new() -> Self {
        Self {
            locals: Vec::new(),
            open: Vec::new(),
            blocks: Vec::new(),
        }
    }
}
