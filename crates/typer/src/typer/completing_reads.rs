//! Comparisons and computations on types repeated after completing the definitions they read, as
//! dotty completes a symbol on a read of its info.

use super::Typer;
use super::type_ops::TypeOps;
use crate::symbols::Completion;
use rustc_hash::FxHashSet;
use tasty::{Kind, SymbolId, TypeId};

impl Typer<'_> {
    /// Tells whether `a` conforms to `b`, constraining type variables, by a comparison that reads
    /// completed definitions (`comparing`).
    pub fn conforms_completing(&mut self, a: TypeId, b: TypeId) -> bool {
        self.comparing(|t| t.conforms(a, b))
    }

    /// Tells whether `a` conforms to `b`, keeping only necessary constraints (dotty's
    /// `necessarySubType`), by a comparison that reads completed definitions (`comparing`).
    pub fn necessarily_conforms(&mut self, a: TypeId, b: TypeId) -> bool {
        self.comparing(|t| t.u.is_necessary_subtype_in(a, b, t.constraint))
    }

    /// Runs `compare`, a comparison of types; if it read the base classes of classes or the infos
    /// of members not completed yet, as `Exit extends ZIO` or `type This = B` in a later file,
    /// undoes its constraints, completes them and runs it again.
    fn comparing(&mut self, mut compare: impl FnMut(&mut TypeOps<'_>) -> bool) -> bool {
        let mut attempted = FxHashSet::default();
        loop {
            let before = self.constraint.attempt();
            let constraint = &mut self.constraint;
            let (ok, reads) = self.u.with_placeholder_reads(|u| compare(&mut TypeOps { u, constraint }));
            let pending = self.pending_reads(reads, &mut attempted);
            if pending.is_empty() {
                return ok;
            }

            self.constraint.abandon(before);
            pending.into_iter().for_each(|s| self.complete(s));
        }
    }

    /// Runs `compute`, a computation on types without effects; if it read the base classes of
    /// classes or the infos of members not completed yet, completes them and runs it again.
    pub fn completing<R>(&mut self, compute: impl FnMut(&mut Self) -> R) -> R {
        self.completing_reads(compute, |_, _, _| true)
    }

    /// Runs `find`, a member lookup, as `completing` does, but leaves the methods it read and the
    /// members it found as they are, as `object S` found with `trait S` by the name `S` in the
    /// parents of the trait, or `type R = A` found with `object R` by the path of `import R.*`: only
    /// the classes, type members and values that make up the type searched are completed.
    pub fn completing_prefix(&mut self, find: impl FnMut(&mut Self) -> Vec<SymbolId>) -> Vec<SymbolId> {
        self.completing_reads(find, |found, s, kind| kind != Kind::Def && !found.contains(&s))
    }

    /// Runs `check`, a question about types, as `completing` does, but completes only the classes
    /// and type members it read, no methods or values, whose inferred types may need the
    /// definition being completed.
    pub fn completing_types<R>(&mut self, check: impl FnMut(&mut Self) -> R) -> R {
        self.completing_reads(check, |_, _, kind| matches!(kind, Kind::Class | Kind::Type))
    }

    /// Runs `compute` as `completing` does, but completes only the symbols it read that `completed`
    /// selects by the result, the symbol and its kind.
    fn completing_reads<R>(
        &mut self,
        mut compute: impl FnMut(&mut Self) -> R,
        completed: impl Fn(&R, SymbolId, Kind) -> bool,
    ) -> R {
        let mut attempted = FxHashSet::default();
        loop {
            let outer = self.u.watch_placeholder_reads();
            let result = compute(self);
            let mut reads = self.u.end_placeholder_watch(outer);
            reads.retain(|&s| completed(&result, s, self.u.symbol(s).kind));
            let pending = self.pending_reads(reads, &mut attempted);
            if pending.is_empty() {
                return result;
            }
            pending.into_iter().for_each(|s| self.complete(s));
        }
    }

    /// Selects from `reads` the symbols still to be completed and not in `attempted`, and adds them
    /// to `attempted`.
    fn pending_reads(&self, mut reads: Vec<SymbolId>, attempted: &mut FxHashSet<SymbolId>) -> Vec<SymbolId> {
        reads.retain(|&s| {
            matches!(self.syms.completions.get(&s), Some(Completion::Pending { .. })) && attempted.insert(s)
        });
        reads
    }
}
