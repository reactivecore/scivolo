// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/OverridingPairs.scala
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//! The overriding pairs of inherited members (dotty's `OverridingPairs.Cursor`).

use super::super::Typer;
use super::OverrideChecks;
use super::inherited_conflicts::is_synthesized_case_member;
use super::result_types::is_checked_term;
use names::nme;
use rustc_hash::FxHashMap;
use std::collections::HashSet;
use syntax::ast::flags as f;
use tasty::tags::{ABSTRACT, OVERRIDE};
use tasty::{SymbolId, Type, TypeId};

/// The parents of a class: their types as written and their classes.
pub struct Parents {
    types: Vec<TypeId>,
    classes: Vec<SymbolId>,
    /// For each base class seen, the indices of the parents that check its pairs for the class.
    sub: FxHashMap<SymbolId, Vec<usize>>,
}

impl Parents {
    /// Collects the parents of class `cls`.
    pub fn of(t: &mut Typer<'_>, cls: SymbolId) -> Parents {
        let (mut types, mut classes) = (Vec::new(), Vec::new());
        for p in t.u.parents(cls) {
            if let Some(c) = t.u.class_symbol(p) {
                types.push(p);
                classes.push(c);
            }
        }
        Parents { types, classes, sub: FxHashMap::default() }
    }
}

impl OverrideChecks {
    /// The pairs of inherited members, the overriding one first, that the class's own members and
    /// its parents do not already check (dotty's `OverridingPairs.Cursor` without own members),
    /// as `foo` of `trait B[X] extends A[X]` over `foo` of `A` in `object C extends B[Int]`, which
    /// match in `C` but not in `B`. Names the class declares are left to its own members' checks.
    pub fn inherited_pairs(&self, t: &mut Typer<'_>) -> Vec<(SymbolId, SymbolId)> {
        let mut parents = Parents::of(t, self.cls);

        let own = term_names(t, self.cls);
        let names_of: Vec<HashSet<String>> = self.bases.iter().map(|&b| term_names(t, b)).collect();
        let mut names = Vec::new();
        for (i, a) in names_of.iter().enumerate() {
            for b in &names_of[i + 1..] {
                let shared = a.intersection(b).filter(|&n| !own.contains(n));
                names.extend(shared.filter(|&n| !names.contains(n)).cloned().collect::<Vec<_>>());
            }
        }

        let mut pairs = Vec::new();
        for name in names {
            let entries = self.pair_entries(t, &name);
            let first_owner = entries.first().and_then(|&d| t.u.symbol(d).owner);
            if first_owner.is_some_and(|o| is_synthesized_case_member(t.u, self.cls, o, &name)) {
                continue;
            }
            let mut visited = HashSet::new();
            for (k, &d) in entries.iter().enumerate() {
                if visited.contains(&d) {
                    continue;
                }
                for &m in &entries[k + 1..] {
                    let (od, om) = (t.u.symbol(d).owner, t.u.symbol(m).owner);
                    if od == om || !t.matches_loosely(self.site, d, m) {
                        continue;
                    }
                    visited.insert(m);
                    if !self.handled_by_parent(t, &mut parents, d, m) {
                        pairs.push((d, m));
                    }
                }
            }
        }
        pairs
    }

    /// Whether a parent deriving from the owners of `d` and `m` as the class does already checks
    /// the pair (dotty's `isHandledByParent` with RefChecks' `canBeHandledByParent`): the members
    /// match seen from the parent, its linearization has `d`'s owner first or it is a Java class,
    /// and `m` is not `abstract override`.
    fn handled_by_parent(&self, t: &mut Typer<'_>, parents: &mut Parents, d: SymbolId, m: SymbolId) -> bool {
        let (Some(od), Some(om)) = (t.u.symbol(d).owner, t.u.symbol(m).owner) else { return false };
        let common = self.common_sub_parents(t, parents, (od, om));
        if common.is_empty() || abs_override(t, m) {
            return false;
        }
        common.into_iter().any(|i| {
            let parent = parents.classes[i];
            let this = crate::defn::type_ref(t.u, parent);
            let this = t.u.intern_type(Type::This(this));
            let matching =
                t.u.symbol(d).run_name() == t.u.symbol(m).run_name() && t.matches_loosely(this, d, m);
            let ordered = t.u.linearization(parent).into_iter().find(|&b| b == od || b == om) == Some(od);
            matching && (ordered || t.u.is_java_defined(parent))
        })
    }

    /// The indices of the parents that derive from base classes `a` and `b` as the class does
    /// (dotty's `subParents` of both intersected).
    pub fn common_sub_parents(
        &self,
        t: &mut Typer<'_>,
        parents: &mut Parents,
        (a, b): (SymbolId, SymbolId),
    ) -> Vec<usize> {
        let of_b = self.sub_parents(t, parents, b);
        self.sub_parents(t, parents, a).into_iter().filter(|i| of_b.contains(i)).collect()
    }

    /// The indices of the parents deriving from base class `bc` whose `bc` base type is the
    /// class's (dotty's `subParents` with `isSubParent`).
    fn sub_parents(&self, t: &mut Typer<'_>, parents: &mut Parents, bc: SymbolId) -> Vec<usize> {
        if let Some(found) = parents.sub.get(&bc) {
            return found.clone();
        }
        let generic = !t.u.type_params(bc).is_empty();
        let own = if generic { t.u.base_type(self.site, bc) } else { None };
        let mut found = Vec::new();
        for (i, (&ty, &c)) in parents.types.iter().zip(&parents.classes).enumerate() {
            if !t.u.derives_from(c, bc) {
                continue;
            }
            let same = !generic
                || {
                    let theirs = t.u.base_type(ty, bc);
                    theirs == own
                        || matches!((theirs, own), (Some(a), Some(b)) if t.u.is_subtype(a, b) && t.u.is_subtype(b, a))
                };
            if same {
                found.push(i);
            }
        }
        parents.sub.insert(bc, found.clone());
        found
    }

    /// The checked terms named `name` of the base classes, overriding candidates first: the
    /// concrete ones, then the abstract ones, each from the nearest base class on.
    fn pair_entries(&self, t: &mut Typer<'_>, name: &str) -> Vec<SymbolId> {
        let mut found = Vec::new();
        for &b in &self.bases {
            let decls = t.u.symbol(b).decls.clone();
            for d in decls.into_iter().rev() {
                let s = t.u.symbol(d);
                if s.name == name && !s.is_private() && is_checked_term(t, d) {
                    t.complete(d);
                    found.push(d);
                }
            }
        }
        let (mut concrete, deferred): (Vec<SymbolId>, Vec<SymbolId>) =
            found.into_iter().partition(|&d| t.is_concrete(d));
        concrete.extend(deferred);
        concrete
    }
}

/// Whether member `s` is `abstract override`.
fn abs_override(t: &Typer<'_>, s: SymbolId) -> bool {
    let flags = t.u.symbol(s).flags;
    t.syms.flags.get(&s).is_some_and(|fl| fl.is(f::ABS_OVERRIDE))
        || flags.has(ABSTRACT) && flags.has(OVERRIDE)
}

/// The names of the non-private term members class `c` declares, its local dummy aside.
fn term_names(t: &Typer<'_>, c: SymbolId) -> HashSet<String> {
    let decls = t.u.symbol(c).decls.iter().map(|&d| t.u.symbol(d));
    let members = decls.filter(|s| !s.is_private() && s.is_term_member());
    members.filter(|s| !s.name.starts_with(nme::LOCAL_DUMMY_PREFIX)).map(|s| s.name.clone()).collect()
}
