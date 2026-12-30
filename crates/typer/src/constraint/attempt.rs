// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TyperState.scala
//! Attempts given up: their changes undone and the type variables they made discarded (dotty's
//! uncommitted `TyperState` dropped with its `ownedVars`).

use super::Constraint;
use super::avoid::Escape;
use tasty::{Changes, Mark, TypeVars, VarId};

/// The state of a constraint before an attempt.
#[derive(Clone, Copy, PartialEq)]
pub struct Attempt {
    mark: Mark,
    vars: usize,
    escaped: Option<Escape>,
}

/// What an attempt changed, undone until it is resumed.
pub struct SetAside {
    changes: Changes,
    /// The variables it made that were neither discarded nor kept.
    made: Vec<usize>,
    escaped: Option<Escape>,
}

/// Whether a variable is discarded with an abandoned attempt, kept from that, or neither yet.
#[derive(Clone, Copy, PartialEq)]
pub enum Fate {
    Open,
    Kept,
    Discarded,
}

impl Constraint {
    pub fn attempt(&self) -> Attempt {
        Attempt { mark: self.mark(), vars: self.vars.len(), escaped: self.escaped }
    }

    /// Undoes the changes since `a`, a local symbol escaping included, and discards the variables
    /// made since, but kept ones.
    pub fn abandon(&mut self, a: Attempt) {
        self.rollback(a.mark);
        self.escaped = a.escaped;
        self.settle_from(a.vars, Fate::Discarded);
    }

    /// Undoes the changes since `a` as `abandon` does and gives them, for `resume`.
    pub fn set_aside(&mut self, a: Attempt) -> SetAside {
        let made = (a.vars..self.vars.len()).filter(|&i| self.fates[i] == Fate::Open).collect();
        let aside = SetAside { changes: self.changes_since(a.mark), made, escaped: self.escaped };
        self.abandon(a);
        aside
    }

    /// Makes the changes `aside` holds again, in the state its attempt started from.
    pub fn resume(&mut self, aside: SetAside) {
        for &i in &aside.made {
            self.fates[i] = Fate::Open;
        }
        self.redo(aside.changes);
        for i in aside.made {
            self.sync_pending(i);
        }
        self.escaped = aside.escaped;
    }

    /// Keeps the variables made since `a` from being discarded, and their changes since `a` from
    /// being undone; changes to older variables stay undoable.
    pub fn keep(&mut self, a: Attempt) {
        self.settle_from(a.vars, Fate::Kept);
        let older: Vec<_> = self.log.drain(a.mark.0..).filter(|c| c.var < a.vars).collect();
        self.log.extend(older);
        self.keep_changes();
    }

    /// Lists the variables made before `trial` that changed from `a` to `b`, a later state, if no
    /// local symbol escaped meanwhile.
    pub fn older_vars_changed(&self, trial: Attempt, (a, b): (Attempt, Attempt)) -> Option<Vec<VarId>> {
        let changed = self.log.get(a.mark.0..b.mark.0).filter(|_| a.escaped == b.escaped)?;
        Some(changed.iter().filter(|c| c.var < trial.vars).map(|c| VarId(c.var as u32)).collect())
    }

    /// Keeps the instances of the variables made from `a` to `b`, the current state, from being
    /// undone by abandoning `a` or an earlier attempt.
    pub fn keep_instances(&mut self, (a, b): (Attempt, Attempt)) {
        debug_assert!(b.mark.0 == self.log.len());
        let changed: Vec<_> = self.log.drain(a.mark.0..).collect();
        let vars = &self.vars;
        let made = a.vars..b.vars;
        self.log
            .extend(changed.into_iter().filter(|c| !made.contains(&c.var) || vars[c.var].instance.is_none()));
        self.keep_changes();
    }

    /// Tells whether `v` was made since `a`.
    pub fn made_since(&self, a: Attempt, v: VarId) -> bool {
        v.0 as usize >= a.vars
    }

    fn settle_from(&mut self, from: usize, fate: Fate) {
        for (i, f) in self.fates.iter_mut().enumerate().skip(from).filter(|(_, f)| **f == Fate::Open) {
            *f = fate;
            if fate == Fate::Discarded {
                self.pending.remove(&(i as u32));
            }
        }
    }

    /// Whether `v` is neither instantiated nor made by an abandoned attempt.
    pub fn is_pending(&self, v: VarId) -> bool {
        self.instance(v).is_none() && self.fates[v.0 as usize] != Fate::Discarded
    }

    /// Lists the pending variables of id `from` or later, by id.
    pub fn pending_from(&self, from: usize) -> impl Iterator<Item = VarId> + '_ {
        debug_assert!(
            self.pending
                .iter()
                .copied()
                .eq((0..self.vars.len() as u32).filter(|&i| self.is_pending(VarId(i))))
        );
        self.pending.range(from as u32..).map(|&i| VarId(i))
    }

    /// Updates the pending set after entry `i` changed.
    pub fn sync_pending(&mut self, i: usize) {
        if self.is_pending(VarId(i as u32)) {
            self.pending.insert(i as u32);
        } else {
            self.pending.remove(&(i as u32));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tasty::Universe;

    fn var(c: &mut Constraint, u: &mut Universe) -> VarId {
        let t = c.fresh(u);
        let Some(v) = u.var(t) else { unreachable!() };
        v
    }

    #[test]
    fn an_abandoned_attempt_leaves_no_pending_variable() {
        let (mut c, mut u) = (Constraint::default(), Universe::empty());
        let outer = var(&mut c, &mut u);
        let a = c.attempt();
        let inner = var(&mut c, &mut u);
        c.instantiate(outer, tasty::ANY);
        c.abandon(a);
        assert!(c.is_pending(outer));
        assert!(!c.is_pending(inner));
        assert_eq!(c.pending_from(0).collect::<Vec<_>>(), [outer]);
    }

    #[test]
    fn a_resumed_attempt_has_its_variables_and_changes_again() {
        let (mut c, mut u) = (Constraint::default(), Universe::empty());
        let outer = var(&mut c, &mut u);
        let first = c.attempt();
        let inner = var(&mut c, &mut u);
        c.instantiate(outer, tasty::ANY);
        let aside = c.set_aside(first);
        assert!(c.is_pending(outer) && !c.is_pending(inner));
        let second = c.attempt();
        let dropped = var(&mut c, &mut u);
        c.instantiate(outer, tasty::NOTHING);
        c.abandon(second);
        c.resume(aside);
        assert_eq!(c.instance(outer), Some(tasty::ANY));
        assert!(!c.is_pending(dropped));
        assert_eq!(c.pending_from(0).collect::<Vec<_>>(), [inner]);
    }

    #[test]
    fn kept_variables_and_their_instances_survive_an_abandoned_attempt() {
        let (mut c, mut u) = (Constraint::default(), Universe::empty());
        let outer = var(&mut c, &mut u);
        let a = c.attempt();
        let completion = c.attempt();
        let nested = c.attempt();
        let dropped = var(&mut c, &mut u);
        c.abandon(nested);
        let kept = var(&mut c, &mut u);
        let instantiated = var(&mut c, &mut u);
        c.instantiate(instantiated, tasty::ANY);
        c.instantiate(outer, tasty::ANY);
        c.keep(completion);
        c.abandon(a);
        assert!(!c.is_pending(dropped));
        assert!(c.is_pending(kept));
        assert_eq!(c.instance(instantiated), Some(tasty::ANY));
        assert!(c.is_pending(outer));
        assert_eq!(c.pending_from(0).collect::<Vec<_>>(), [outer, kept]);
    }

    #[test]
    fn kept_instances_survive_an_abandoned_attempt_and_open_variables_do_not() {
        let (mut c, mut u) = (Constraint::default(), Universe::empty());
        let outer = var(&mut c, &mut u);
        let a = c.attempt();
        let instantiated = var(&mut c, &mut u);
        let open = var(&mut c, &mut u);
        c.instantiate(instantiated, tasty::ANY);
        c.instantiate(outer, tasty::ANY);
        c.keep_instances((a, c.attempt()));
        c.abandon(a);
        assert_eq!(c.instance(instantiated), Some(tasty::ANY));
        assert!(!c.is_pending(open));
        assert_eq!(c.pending_from(0).collect::<Vec<_>>(), [outer]);
    }
}
