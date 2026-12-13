// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/ElimErasedValueType.scala
//! Inherited methods with the same erased signature that do not match (dotty's
//! `ElimErasedValueType.checkNoClashes` for two inherited members).

use super::super::Typer;
use super::OverrideChecks;
use super::inherited_pairs::Parents;
use super::name_clashes::at_run_time;
use std::collections::HashSet;
use tasty::{Kind, SymbolId};

impl OverrideChecks {
    /// Determines the first two methods of the same name and erased signature that the class
    /// inherits from base classes no parent derives from both as the class does, and that do not
    /// match, as `get` of `trait B extends A[Base]` and of `A[Sub]` in
    /// `class C extends B with A[Sub]`.
    pub fn inherited_clash(&self, t: &mut Typer<'_>) -> Option<(SymbolId, SymbolId)> {
        let mut parents = Parents::of(t, self.cls);
        let names_of: Vec<HashSet<String>> = self.bases.iter().map(|&b| method_names(t, b)).collect();
        let mut names = Vec::new();
        for (i, a) in names_of.iter().enumerate() {
            for b in &names_of[i + 1..] {
                let shared = a.intersection(b);
                names.extend(shared.filter(|&n| !names.contains(n)).cloned().collect::<Vec<_>>());
            }
        }

        for name in names {
            let entries = self.clash_entries(t, &name);
            let mut visited = HashSet::new();
            for (k, &d) in entries.iter().enumerate() {
                if visited.contains(&d) {
                    continue;
                }
                for &m in &entries[k + 1..] {
                    let (Some(od), Some(om)) = (t.u.symbol(d).owner, t.u.symbol(m).owner) else { continue };
                    if od == om || t.u.erased_method(d) != t.u.erased_method(m) {
                        continue;
                    }
                    visited.insert(m);
                    if self.common_sub_parents(t, &mut parents, (od, om)).is_empty()
                        && !self.matches_after_elim_repeated(t, d, m)
                    {
                        return Some((d, m));
                    }
                }
            }
        }
        None
    }

    /// The methods of the base classes with run-time name `name`, completed with their
    /// erased classes: the concrete ones, then the abstract ones, each from the nearest base
    /// class on.
    fn clash_entries(&self, t: &mut Typer<'_>, name: &str) -> Vec<SymbolId> {
        let mut found = Vec::new();
        for &b in &self.bases {
            let decls = t.u.symbol(b).decls.clone();
            for d in decls.into_iter().rev() {
                if t.u.symbol(d).run_name() == name && t.u.symbol(d).kind == Kind::Def && at_run_time(t.u, d)
                {
                    t.complete(d);
                    t.complete_erased_classes(d);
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

/// The run-time names of the methods class `c` declares.
fn method_names(t: &Typer<'_>, c: SymbolId) -> HashSet<String> {
    let decls = t.u.symbol(c).decls.iter().copied();
    let methods = decls.filter(|&d| t.u.symbol(d).kind == Kind::Def && at_run_time(t.u, d));
    methods.map(|d| t.u.symbol(d).run_name().to_string()).collect()
}
