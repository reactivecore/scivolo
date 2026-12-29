//! The states of a constraint, numbered by its changes, and what is remembered for the current one.

use super::{Constraint, Entry};
use rustc_hash::FxHashMap;
use tasty::{TypeId, VarId};

/// A change of the variable at index `var`: its entry before, and the number of the change.
pub struct Change {
    pub var: usize,
    pub before: Entry,
    number: u64,
}

/// A state of the bounds and instances of the variables: when it is the same as earlier, so are
/// those of the variables there were then.
#[derive(Clone, Copy, Default, PartialEq)]
struct State {
    /// The last change not undone.
    last: u64,
    /// The last change when some were kept from being undone.
    kept: u64,
}

/// The number of the last change made and what holds for one state.
#[derive(Default)]
pub struct States {
    changes: u64,
    kept: u64,
    at: State,
    approximations: FxHashMap<VarId, TypeId>,
}

impl Constraint {
    fn state(&self) -> State {
        State { last: self.log.last().map_or(0, |c| c.number), kept: self.states.kept }
    }

    /// Logs the variable at index `var` before a change.
    pub fn log_change(&mut self, var: usize) {
        self.states.changes += 1;
        self.log.push(Change { var, before: self.vars[var], number: self.states.changes });
    }

    /// Starts states other than all before, once changes left the log without being undone.
    pub fn keep_changes(&mut self) {
        self.states.changes += 1;
        self.states.kept = self.states.changes;
    }

    /// Finds the approximation by wildcards remembered for `v` in the current state.
    pub fn approximation(&self, v: VarId) -> Option<TypeId> {
        (self.states.at == self.state()).then(|| self.states.approximations.get(&v).copied())?
    }

    /// Remembers that `v` is approximated by `wild`, which must depend on the bounds and instances of
    /// variables alone, until one changes.
    pub fn remember_approximation(&mut self, v: VarId, wild: TypeId) {
        let state = self.state();
        if self.states.at != state {
            self.states.at = state;
            self.states.approximations.clear();
        }
        self.states.approximations.insert(v, wild);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tasty::{ANY, NOTHING, TypeVars, Universe};

    #[test]
    fn an_approximation_holds_in_the_state_it_was_made_in() {
        let (mut c, mut u) = (Constraint::default(), Universe::empty());
        let [v, w] = std::array::from_fn(|_| {
            let t = c.fresh(&mut u);
            u.var(t).expect("a fresh variable")
        });
        c.instantiate(w, ANY);
        c.remember_approximation(v, ANY);
        assert_eq!(c.approximation(v), Some(ANY));

        let mark = c.mark();
        c.instantiate(v, NOTHING);
        assert_eq!(c.approximation(v), None);
        c.rollback(mark);
        assert_eq!(c.approximation(v), Some(ANY));

        c.instantiate(v, NOTHING);
        c.rollback(mark);
        c.instantiate(v, NOTHING);
        assert_eq!(c.approximation(v), None);
    }

    #[test]
    fn an_approximation_is_dropped_when_changes_are_kept() {
        let (mut c, mut u) = (Constraint::default(), Universe::empty());
        let attempt = c.attempt();
        let t = c.fresh(&mut u);
        let v = u.var(t).expect("a fresh variable");
        c.remember_approximation(v, ANY);
        c.instantiate(v, NOTHING);
        c.keep(attempt);
        assert_eq!(c.approximation(v), None);

        let attempt = c.attempt();
        let t = c.fresh(&mut u);
        let w = u.var(t).expect("a fresh variable");
        c.remember_approximation(w, ANY);
        c.instantiate(w, NOTHING);
        c.keep_instances((attempt, c.attempt()));
        assert_eq!(c.approximation(w), None);
    }

    #[test]
    fn an_approximation_is_dropped_when_bounds_change_or_changes_are_made_again() {
        let (mut c, mut u) = (Constraint::default(), Universe::empty());
        let t = c.fresh(&mut u);
        let v = u.var(t).expect("a fresh variable");
        let attempt = c.attempt();
        c.set(v, NOTHING, NOTHING);
        let aside = c.set_aside(attempt);
        c.remember_approximation(v, ANY);
        c.resume(aside);
        assert_eq!(c.approximation(v), None);

        c.remember_approximation(v, NOTHING);
        c.set(v, NOTHING, ANY);
        assert_eq!(c.approximation(v), None);
    }
}
