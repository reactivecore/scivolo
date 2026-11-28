//! The references whose info a cycle check (`non_cyclic`) found free of cycles, reused when the
//! check reaches the same reference again in a state that gives the same outcome.

use rustc_hash::FxHashMap;
use tasty::TypeId;

/// A reference and the state its info is checked in.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct RefState {
    pub t: TypeId,
    pub variance: i8,
    pub nested_ok: bool,
    pub cycle_ok: bool,
}

/// What a check of a reference's info without a cycle depended on.
struct Checked {
    /// The references whose lock it tested, each with whether it was locked when the check began.
    tested: Vec<(TypeId, bool)>,
    /// How much deeper than its start the check went.
    depth: u32,
}

/// The checks of reference infos that found no cycle, and what the running ones depend on.
#[derive(Default)]
pub struct CheckedRefs {
    done: FxHashMap<RefState, Checked>,
    tested: Vec<TypeId>,
    deepest: u32,
    partial: bool,
}

/// Where a check of a reference's info began.
pub struct Start {
    tested: usize,
    deepest: u32,
    depth: u32,
    partial: bool,
}

impl CheckedRefs {
    /// Records that the check tested whether `t` is locked.
    pub fn tested(&mut self, t: TypeId) {
        self.tested.push(t);
    }

    /// Records that the check reached `depth`.
    pub fn reached(&mut self, depth: u32) {
        self.deepest = self.deepest.max(depth);
    }

    /// Records that the check skipped a symbol still being completed.
    pub fn skipped(&mut self) {
        self.partial = true;
    }

    /// Determines whether checking `state` at `depth` with `locked` gives the outcome of an
    /// earlier check that found no cycle: it reaches no deeper than `max_depth` and each
    /// reference it tested is locked as it was then. If so, records what that check depended on.
    pub fn reuse(&mut self, state: RefState, locked: &[TypeId], depth: u32, max_depth: u32) -> bool {
        let Some(c) = self.done.get(&state) else { return false };
        if depth + c.depth > max_depth || c.tested.iter().any(|&(t, was)| locked.contains(&t) != was) {
            return false;
        }
        self.tested.extend(c.tested.iter().map(|&(t, _)| t));
        self.deepest = self.deepest.max(depth + c.depth);
        true
    }

    /// Begins a check of a reference's info at `depth`.
    pub fn start(&mut self, depth: u32) -> Start {
        let start = Start { tested: self.tested.len(), deepest: self.deepest, depth, partial: self.partial };
        (self.deepest, self.partial) = (depth, false);
        start
    }

    /// Ends the check of `state` begun at `start` with `locked` as when it began; keeps it for
    /// reuse if it found no cycle (`ok`) and skipped no symbol.
    pub fn finish(&mut self, state: RefState, start: Start, locked: &[TypeId], ok: bool) {
        let mut refs = self.tested.split_off(start.tested);
        refs.sort_unstable_by_key(|t| t.0);
        refs.dedup();
        self.tested.extend_from_slice(&refs);
        if ok && !self.partial {
            let tested = refs.into_iter().map(|t| (t, locked.contains(&t))).collect();
            self.done.insert(state, Checked { tested, depth: self.deepest - start.depth });
        }
        self.deepest = self.deepest.max(start.deepest);
        self.partial |= start.partial;
    }
}
