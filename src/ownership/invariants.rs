use super::Declared;
use super::flow::{forward, name};
use super::ir::{Block, BlockId, Body, LocalId, OpenId, OperationKind, Role, Terminator};

fn require_block_values(declared: Declared<'_>, body: &Body, block: &Block, holds: &mut [bool]) {
    for operation in &block.operations {
        match operation.kind {
            OperationKind::Declare(LocalId(local)) | OperationKind::Make(LocalId(local)) => {
                holds[local] = true;
            }
            OperationKind::Move { to, .. } => holds[to.0] = true,
            OperationKind::Read(LocalId(local))
            | OperationKind::Change(LocalId(local))
            | OperationKind::Assign(LocalId(local)) => {
                assert!(
                    holds[local],
                    "'{}' has a value on every path to its use at {}:{}",
                    name(declared, body, LocalId(local)),
                    operation.position.line,
                    operation.position.column
                );
            }
            OperationKind::HandOver(_) | OperationKind::Release(..) | OperationKind::Check(_) => {}
        }
    }
}

pub(super) fn require_values(declared: Declared<'_>, body: &Body) {
    forward(
        body,
        vec![false; body.locals.len()],
        |BlockId(block), holds| {
            require_block_values(declared, body, &body.blocks[block], holds);
        },
        |_, _, holds| holds.clone(),
        |known, arriving| known.iter().zip(arriving).map(|(a, b)| *a && *b).collect(),
    );
}

fn is_open(body: &Body, mut open: Option<OpenId>, local: LocalId) -> bool {
    while let Some(OpenId(resource)) = open {
        let resource = &body.open[resource];
        if resource.local == local {
            return true;
        }
        open = resource.outer;
    }
    false
}

fn follow_resources(body: &Body, block: &Block, holds: &mut [bool]) {
    for operation in &block.operations {
        match operation.kind {
            OperationKind::Declare(LocalId(local)) => {
                holds[local] = body.locals[local].role == Role::Owner;
            }
            OperationKind::Make(LocalId(local)) => holds[local] = true,
            OperationKind::Move { from, to } => {
                holds[from.0] = false;
                holds[to.0] = body.locals[to.0].role != Role::Lent;
            }
            OperationKind::HandOver(LocalId(local)) | OperationKind::Release(LocalId(local), _) => {
                holds[local] = false
            }
            OperationKind::Check(open) => {
                for (local, held) in holds.iter().enumerate() {
                    assert!(
                        !held || is_open(body, open, LocalId(local)),
                        "an error releases every resource that is still held"
                    );
                }
            }
            OperationKind::Read(_) | OperationKind::Change(_) | OperationKind::Assign(_) => {}
        }
    }
    let results = match block.terminator {
        Terminator::Return => 1,
        Terminator::Fail => 0,
        Terminator::Jump(_) | Terminator::Branch(..) => return,
    };
    assert!(
        holds.iter().filter(|held| **held).count() <= results,
        "only a result leaves a function"
    );
}

pub(super) fn require_releases(body: &Body) {
    forward(
        body,
        vec![false; body.locals.len()],
        |BlockId(block), holds| follow_resources(body, &body.blocks[block], holds),
        |_, _, holds| holds.clone(),
        |known, arriving| known.iter().zip(arriving).map(|(a, b)| *a || *b).collect(),
    );
}
