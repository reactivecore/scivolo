// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/OrderingConstraint.scala
//! Bounds that are type members of a variable, compared again once it has an instance.

use super::Constraint;
use super::valid_bounds::dealiased;
use crate::typer::zonk::zonked;
use tasty::{NOTHING, Type, TypeId, TypeVars, Universe, VarId};

/// A bound of a variable that selects a type member on another variable, as `?T >: ?s.St`.
pub struct SelectedBound {
    bounded: VarId,
    member: TypeId,
    lower: bool,
}

impl Constraint {
    /// Finds the bounds of the variables without instance that select a type member on `v`.
    pub fn bounds_selected_on(&self, u: &Universe, v: VarId) -> Vec<SelectedBound> {
        let mut found = Vec::new();
        for bounded in self.pending_from(0).filter(|&w| w != v) {
            let (lo, hi) = self.bounds(bounded);
            for (bound, lower) in [(lo, true), (hi, false)] {
                let members = u.operands(bound, lower).into_iter().filter(|&p| selects_on(u, p, v));
                found.extend(members.map(|member| SelectedBound { bounded, member, lower }));
            }
        }
        found
    }

    /// Drops the type members of `v`, instantiated to `Nothing`, from the lower bounds of the other
    /// variables: `x.St` is `Nothing` there (dotty's `derivedSelect` on `Nothing`).
    pub fn drop_selected_on(&mut self, u: &mut Universe, v: VarId) {
        for SelectedBound { bounded, lower, .. } in self.bounds_selected_on(u, v) {
            let (lo, hi) = self.bounds(bounded);
            if lower {
                let mut rest = u.operands(lo, true);
                rest.retain(|&p| !selects_on(u, p, v));
                let lo = rest.into_iter().reduce(|a, b| u.lub(a, b)).unwrap_or(NOTHING);
                self.set(bounded, lo, hi);
            }
        }
    }

    /// Compares each variable of `selected` with what its bound stands for now, which orders and
    /// joins variables: `?T >: ?s.St` and `?U >: ?s.St` for `?s` instantiated to a union of a
    /// `W[?T]` and a `W[?U]`, with `type W[T] = S { type St = T }`, make `?T` and `?U` one, as
    /// `In[?T]` and `In[?U]` have been compared through `?s.St`. False if one does not hold.
    pub fn satisfies_selected(&mut self, u: &mut Universe, selected: &[SelectedBound]) -> bool {
        selected.iter().all(|&SelectedBound { bounded, member, lower }| {
            let zonked = zonked(u, self, member, false);
            let alias = dealiased(u, zonked, lower);
            let var = u.intern_type(Type::Var(bounded));
            match lower {
                _ if alias == zonked => true,
                true => self.satisfiable(u, alias, var),
                false => self.satisfiable(u, var, alias),
            }
        })
    }
}

/// Checks whether `t` selects a type member on a variable.
pub fn is_selected_on_var(u: &Universe, t: TypeId) -> bool {
    matches!(*u.ty(t), Type::Sym(Some(prefix), _) | Type::TypeRef(prefix, _) if u.var(prefix).is_some())
}

/// Checks whether `t` selects a type member on `v`.
fn selects_on(u: &Universe, t: TypeId, v: VarId) -> bool {
    match *u.ty(t) {
        Type::Sym(Some(prefix), _) | Type::TypeRef(prefix, _) => u.var(prefix) == Some(v),
        _ => false,
    }
}
