//! Completion of the base classes of a class before its members are looked up.

use super::Typer;
use crate::symbols::Completion;
use tasty::{SymbolId, Type, Universe};

/// What is left to complete for the base classes of a class.
struct UnfinishedBases {
    /// The classes not completed yet.
    pending: Vec<SymbolId>,
    /// Whether more may be left later: a class is being completed, or a parent names an object not
    /// known yet.
    may_follow: bool,
}

/// The objects that the parents of a class select from.
#[derive(Default)]
struct ParentPrefixes {
    /// The classes of the objects.
    classes: Vec<SymbolId>,
    /// Whether a prefix names nothing known yet.
    unresolved: bool,
}

impl Typer<'_> {
    /// Completes class `c` and the unit's classes among its base classes, and the unit's objects
    /// whose members the parents of classpath classes select, as `Fac.Delegate` in `object Obj
    /// extends Fac.Delegate` read from the classpath while the unit defines `object Fac`, or the
    /// signatures of its classes from Java sources. Once none of them is left or being completed,
    /// the universe remembers that for `c` until what its base classes come from changes.
    pub fn complete_bases(&mut self, c: SymbolId) {
        if self.u.bases_completed(c) {
            debug_assert!({
                let bases = self.u.linearization(c);
                self.unfinished_bases(&bases).pending.is_empty()
            });
            return;
        }
        loop {
            let bases = self.u.linearization(c);
            bases.iter().for_each(|&s| self.complete_java_signature_prefixes(s));
            let unfinished = self.unfinished_bases(&bases);
            if unfinished.pending.is_empty() {
                if !unfinished.may_follow {
                    self.u.mark_bases_completed(c, &bases);
                }
                return;
            }
            unfinished.pending.into_iter().for_each(|s| self.complete(s));
        }
    }

    /// Finds what `complete_bases` has left to complete for the base classes `bases`.
    fn unfinished_bases(&mut self, bases: &[SymbolId]) -> UnfinishedBases {
        let mut classes = Vec::new();
        let mut unresolved = false;
        for &s in bases {
            let prefixes = parent_prefixes(self.u, s);
            classes.extend(prefixes.classes);
            unresolved |= prefixes.unresolved;
        }
        classes.extend(bases);

        let completing = |s| matches!(self.syms.completions.get(s), Some(Completion::Completing(_)));
        let may_follow = unresolved
            || classes.iter().any(completing)
            || !bases.iter().all(|&s| self.java_signature_prefixes_completed(s));
        classes.retain(|s| matches!(self.syms.completions.get(s), Some(Completion::Pending { .. })));
        UnfinishedBases { pending: classes, may_follow }
    }
}

/// Determines the objects that the parents of class `c`, read from TASTy or a Java source, select
/// from: `Fac` for a parent `Fac.Delegate`; none for a class of the unit's Scala sources.
fn parent_prefixes(u: &mut Universe, c: SymbolId) -> ParentPrefixes {
    if u.symbol(c).tree.is_none() && !u.is_from_classfile(c) {
        return ParentPrefixes::default();
    }
    let mut paths = Vec::new();
    for mut t in u.parents(c) {
        while let Type::Applied(p, _) | Type::TypeRef(p, _) | Type::TermRef(p, _) | Type::Sym(Some(p), _) =
            *u.ty(t)
        {
            paths.extend(matches!(u.ty(p), Type::TermRef(..)).then_some(p));
            t = p;
        }
    }
    let named: Vec<Option<SymbolId>> = paths.into_iter().map(|p| u.resolve_ref(p)).collect();
    let unresolved = named.contains(&None);
    let classes = named.into_iter().flatten().filter_map(|s| u.module_class(s)).collect();
    ParentPrefixes { classes, unresolved }
}
