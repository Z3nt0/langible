use super::ir::{Block, BlockId, Body, LocalId, OperationKind, Terminator};
use crate::validate::DeclaredName;

fn successors(terminator: &Terminator) -> impl Iterator<Item = BlockId> {
    let (first, second) = match terminator {
        Terminator::Jump(target) => (Some(*target), None),
        Terminator::Branch(first, second) => (Some(*first), Some(*second)),
        Terminator::Return | Terminator::Fail => (None, None),
    };
    first.into_iter().chain(second)
}

fn follow(names: &[DeclaredName], body: &Body, block: &Block, holds: &mut [bool]) {
    for operation in &block.operations {
        match operation.kind {
            OperationKind::Declare(LocalId(local)) => holds[local] = true,
            OperationKind::Read(LocalId(local))
            | OperationKind::Change(LocalId(local))
            | OperationKind::Assign(LocalId(local)) => {
                assert!(
                    holds[local],
                    "'{}' has a value on every path to its use at {}:{}",
                    names[body.locals[local].binding.0].text,
                    operation.position.line,
                    operation.position.column
                );
            }
            OperationKind::Check => {}
        }
    }
}

pub(super) fn require_values(names: &[DeclaredName], body: &Body) {
    let mut entries: Vec<Option<Vec<bool>>> = body.blocks.iter().map(|_| None).collect();
    entries[0] = Some(vec![false; body.locals.len()]);
    let mut waiting = vec![BlockId(0)];
    while let Some(BlockId(block)) = waiting.pop() {
        let Some(mut holds) = entries[block].clone() else {
            continue;
        };
        let block = &body.blocks[block];
        follow(names, body, block, &mut holds);
        for BlockId(next) in successors(&block.terminator) {
            let entry = &mut entries[next];
            let joined = match entry.as_ref() {
                Some(known) => known.iter().zip(&holds).map(|(a, b)| *a && *b).collect(),
                None => holds.clone(),
            };
            if entry.as_ref() != Some(&joined) {
                *entry = Some(joined);
                waiting.push(BlockId(next));
            }
        }
    }
}
