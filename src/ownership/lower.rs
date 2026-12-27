use super::ir::{Block, Body, Terminator};
use crate::validate::{ValidatedParameter, ValidatedStatement};

pub(super) fn lower(_: &[ValidatedParameter], _: &[ValidatedStatement]) -> Body {
    let mut body = Body::new();
    body.blocks.push(Block {
        operations: Vec::new(),
        terminator: Terminator::Return,
    });
    body
}
