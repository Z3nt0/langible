use std::collections::BTreeSet;

use super::Declared;
use super::ir::{BlockId, Body, LocalId, OperationKind, Release, Role, Terminator};
use crate::{Diagnostic, Position};

fn successors(terminator: &Terminator) -> impl Iterator<Item = BlockId> {
    let (first, second) = match terminator {
        Terminator::Jump(target) => (Some(*target), None),
        Terminator::Branch(first, second) => (Some(*first), Some(*second)),
        Terminator::Return | Terminator::Fail => (None, None),
    };
    first.into_iter().chain(second)
}

pub(super) fn name<'a>(declared: Declared<'a>, body: &Body, LocalId(local): LocalId) -> &'a str {
    body.locals[local]
        .binding
        .map_or("", |id| declared.names[id.0].text.as_str())
}

pub(super) fn forward<State: Clone + PartialEq>(
    body: &Body,
    start: State,
    follow: impl Fn(BlockId, &mut State),
    cross: impl Fn(BlockId, BlockId, &State) -> State,
    join: impl Fn(&State, &State) -> State,
) -> Vec<Option<State>> {
    let mut entries: Vec<Option<State>> = body.blocks.iter().map(|_| None).collect();
    entries[0] = Some(start);
    let mut waiting = vec![BlockId(0)];
    while let Some(block) = waiting.pop() {
        let Some(mut state) = entries[block.0].clone() else {
            continue;
        };
        follow(block, &mut state);
        for next in successors(&body.blocks[block.0].terminator) {
            let arriving = cross(block, next, &state);
            let entry = &mut entries[next.0];
            let joined = match entry.as_ref() {
                Some(known) => join(known, &arriving),
                None => arriving,
            };
            if entry.as_ref() != Some(&joined) {
                *entry = Some(joined);
                waiting.push(next);
            }
        }
    }
    entries
}

pub(super) struct Problem {
    position: Position,
    message: String,
}

impl Problem {
    pub fn place(&self) -> (usize, usize) {
        (self.position.line, self.position.column)
    }

    pub fn into_diagnostic(self) -> Diagnostic {
        Diagnostic::syntax(self.position, self.message)
    }
}

type Loss = (usize, usize);

#[derive(Clone, Default, PartialEq)]
struct Holding {
    held: bool,
    lost: BTreeSet<Loss>,
}

impl Holding {
    fn held() -> Self {
        Self {
            held: true,
            lost: BTreeSet::new(),
        }
    }

    fn lost_at(loss: Loss) -> Self {
        Self {
            held: false,
            lost: BTreeSet::from([loss]),
        }
    }
}

struct Check<'a> {
    declared: Declared<'a>,
    body: &'a Body,
    owners: Vec<LocalId>,
    views: Vec<(LocalId, LocalId)>,
    problems: Vec<Problem>,
}

impl Check<'_> {
    fn owner(&self, local: LocalId) -> Option<usize> {
        self.owners.binary_search_by_key(&local.0, |id| id.0).ok()
    }

    fn view(&self, local: LocalId) -> Option<usize> {
        self.views
            .binary_search_by_key(&local.0, |(id, _)| id.0)
            .ok()
    }

    fn follow(&self, block: usize, index: usize, holdings: &mut [Holding]) {
        let loses = |local, holdings: &mut [Holding]| {
            if let Some(owner) = self.owner(local) {
                holdings[owner] = Holding::lost_at((block, index));
            }
        };
        match self.body.blocks[block].operations[index].kind {
            OperationKind::Declare(local) => {
                if let Some(owner) = self.owner(local) {
                    holdings[owner] = Holding::held();
                }
            }
            OperationKind::Move { from, to } => {
                loses(from, holdings);
                if let Some(owner) = self.owner(to) {
                    holdings[owner] = Holding::held();
                }
            }
            OperationKind::Release(local, Release::Asked) => loses(local, holdings),
            OperationKind::Release(_, Release::Finished | Release::Replaced)
            | OperationKind::Read(_)
            | OperationKind::Change(_)
            | OperationKind::Assign(_)
            | OperationKind::Make(_)
            | OperationKind::HandOver(_)
            | OperationKind::Check(_) => {}
        }
    }

    fn next_round(&self, from: BlockId, round: BlockId, holdings: &[Holding]) -> Vec<Holding> {
        if round.0 > from.0 {
            return holdings.to_vec();
        }
        self.owners
            .iter()
            .zip(holdings)
            .map(|(LocalId(local), holding)| {
                if self.body.locals[*local].block.0 >= round.0 {
                    return Holding::default();
                }
                let lost: BTreeSet<_> = holding
                    .lost
                    .iter()
                    .filter(|(block, _)| *block < round.0)
                    .copied()
                    .collect();
                Holding {
                    held: holding.held || lost.len() < holding.lost.len(),
                    lost,
                }
            })
            .collect()
    }

    fn holdings(&self) -> Vec<Option<Vec<Holding>>> {
        forward(
            self.body,
            vec![Holding::default(); self.owners.len()],
            |BlockId(block), holdings| {
                for index in 0..self.body.blocks[block].operations.len() {
                    self.follow(block, index, holdings);
                }
            },
            |from, next, holdings| self.next_round(from, next, holdings),
            |known, arriving| {
                known
                    .iter()
                    .zip(arriving)
                    .map(|(a, b)| Holding {
                        held: a.held || b.held,
                        lost: a.lost.union(&b.lost).copied().collect(),
                    })
                    .collect()
            },
        )
    }

    fn name(&self, local: LocalId) -> &str {
        name(self.declared, self.body, local)
    }

    fn loss(&self, (block, index): Loss) -> (Position, bool) {
        let operation = &self.body.blocks[block].operations[index];
        let released = matches!(operation.kind, OperationKind::Release(..));
        (operation.position, released)
    }

    fn require_held(&mut self, local: LocalId, position: Position, holdings: &[Holding]) {
        let Some(owner) = self.owner(local) else {
            return;
        };
        let holding = &holdings[owner];
        let first = holding
            .lost
            .iter()
            .map(|loss| self.loss(*loss))
            .min_by_key(|(position, _)| (position.line, position.column));
        let Some((Position { line, column }, released)) = first else {
            return;
        };
        let name = self.name(local);
        let message = match (holding.held, released) {
            (true, true) => format!(
                "'{name}' may have been released at {line}:{column}; use it only in the branches that keep it"
            ),
            (true, false) => format!(
                "'{name}' may have been given away at {line}:{column}; use it only in the branches that keep it"
            ),
            (false, true) => {
                format!("'{name}' was released at {line}:{column}; use it before that line")
            }
            (false, false) => format!(
                "'{name}' was given away at {line}:{column} and cannot be used again; use it before that line"
            ),
        };
        self.problems.push(Problem { position, message });
    }

    fn check_uses(&mut self, block: usize, mut holdings: Vec<Holding>) {
        let body = self.body;
        for (index, operation) in body.blocks[block].operations.iter().enumerate() {
            match operation.kind {
                OperationKind::Read(local)
                | OperationKind::Change(local)
                | OperationKind::Move { from: local, .. }
                | OperationKind::Release(local, Release::Asked) => {
                    self.require_held(local, operation.position, &holdings);
                }
                OperationKind::Release(_, Release::Finished | Release::Replaced)
                | OperationKind::Declare(_)
                | OperationKind::Assign(_)
                | OperationKind::Make(_)
                | OperationKind::HandOver(_)
                | OperationKind::Check(_) => {}
            }
            self.follow(block, index, &mut holdings);
        }
        for round in successors(&body.blocks[block].terminator) {
            if round.0 <= block {
                self.check_round(round, &holdings);
            }
        }
    }

    fn check_round(&mut self, round: BlockId, holdings: &[Holding]) {
        for (owner, holding) in holdings.iter().enumerate() {
            let local = self.owners[owner];
            if self.body.locals[local.0].block.0 >= round.0 {
                continue;
            }
            for loss in holding.lost.iter().filter(|(block, _)| *block >= round.0) {
                let (position, released) = self.loss(*loss);
                let action = if released { "released" } else { "given away" };
                let message = format!(
                    "'{}' is {action} inside a loop, so the next round would not have it; 'set' a new value before the round ends",
                    self.name(local)
                );
                self.problems.push(Problem { position, message });
            }
        }
    }

    fn follow_back(&self, kind: OperationKind, live: &mut [bool]) {
        match kind {
            OperationKind::Declare(local) => {
                if let Some(view) = self.view(local) {
                    live[view] = false;
                }
            }
            OperationKind::Read(local) => {
                if let Some(view) = self.view(local) {
                    live[view] = true;
                }
            }
            OperationKind::Change(_)
            | OperationKind::Assign(_)
            | OperationKind::Make(_)
            | OperationKind::Move { .. }
            | OperationKind::HandOver(_)
            | OperationKind::Release(..)
            | OperationKind::Check(_) => {}
        }
    }

    fn live_after(&self) -> Vec<Vec<bool>> {
        let blocks = &self.body.blocks;
        let mut before = vec![vec![false; self.views.len()]; blocks.len()];
        let mut after = before.clone();
        let mut changed = true;
        while changed {
            changed = false;
            for (index, block) in blocks.iter().enumerate().rev() {
                let mut live = vec![false; self.views.len()];
                for BlockId(next) in successors(&block.terminator) {
                    for (view, used) in live.iter_mut().zip(&before[next]) {
                        *view |= used;
                    }
                }
                after[index].clone_from(&live);
                for operation in block.operations.iter().rev() {
                    self.follow_back(operation.kind, &mut live);
                }
                if before[index] != live {
                    before[index] = live;
                    changed = true;
                }
            }
        }
        after
    }

    fn check_views(&mut self, block: usize, mut live: Vec<bool>) {
        let body = self.body;
        for operation in body.blocks[block].operations.iter().rev() {
            let conflict = match operation.kind {
                OperationKind::Change(owner) => Some((owner, "change")),
                OperationKind::Move { from, .. } => Some((from, "give away")),
                OperationKind::Release(owner, Release::Asked) => Some((owner, "release")),
                OperationKind::Release(owner, Release::Replaced) => Some((owner, "replace")),
                OperationKind::Release(_, Release::Finished)
                | OperationKind::Declare(_)
                | OperationKind::Read(_)
                | OperationKind::Assign(_)
                | OperationKind::Make(_)
                | OperationKind::HandOver(_)
                | OperationKind::Check(_) => None,
            };
            if let Some((owner, action)) = conflict {
                let looking = self
                    .views
                    .iter()
                    .zip(&live)
                    .find(|((_, looked_at), live)| **live && *looked_at == owner);
                if let Some(((view, _), _)) = looking {
                    let view = self.name(*view);
                    let message = format!(
                        "cannot {action} '{}' while '{view}' is looking at it; use '{view}' for the last time before this line",
                        self.name(owner)
                    );
                    self.problems.push(Problem {
                        position: operation.position,
                        message,
                    });
                }
            }
            self.follow_back(operation.kind, &mut live);
        }
    }
}

pub(super) fn first_problem(declared: Declared<'_>, body: &Body) -> Option<Problem> {
    let mut check = Check {
        declared,
        body,
        owners: Vec::new(),
        views: Vec::new(),
        problems: Vec::new(),
    };
    for (index, local) in body.locals.iter().enumerate() {
        match local.role {
            Role::Owner => check.owners.push(LocalId(index)),
            Role::View { owner } => check.views.push((LocalId(index), owner)),
            Role::Copied | Role::Lent | Role::Unnamed => {}
        }
    }
    let holdings = check.holdings();
    let mut live = check.live_after();
    for (block, holdings) in holdings.into_iter().enumerate() {
        if let Some(holdings) = holdings {
            check.check_uses(block, holdings);
            check.check_views(block, std::mem::take(&mut live[block]));
        }
    }
    check.problems.into_iter().min_by_key(Problem::place)
}
