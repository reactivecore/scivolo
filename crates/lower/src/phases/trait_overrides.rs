//! The methods of local traits that keep their signature where they use local values
//! (`trait_lazies::split`): those a member of a class of the unit overrides, and those an overload
//! with more parameters could clash with once they take the values.

use super::local_free::is_method;
use super::overriding_pairs::matching;
use crate::Lower;
use crate::symbols::has;
use tasty::tags::{LAZY, PRIVATE};
use tasty::{Kind, SymbolId};
use typer::tpd::{TNodeId, Tree};

/// Records in `trait_overridden` the concrete methods of local traits `traits` that a member of
/// a class of `classes` overrides, or that have an overload with more parameters in their trait
/// or its base classes.
pub fn mark_overridden(l: &mut Lower, traits: &[SymbolId], classes: &[SymbolId]) {
    for &t in traits {
        for m in l.u.decls(t).unwrap_or_default() {
            let plain = l.u.symbol(m).kind == Kind::Def
                && is_method(l, Some(m))
                && ![LAZY, PRIVATE].iter().any(|&f| has(l.u, m, f))
                && !l.u.is_module(m)
                && !l.u.is_deferred(m);
            if plain && (longer_overload(l, t, m) || classes.iter().any(|&c| overridden_in(l, c, m))) {
                l.lifted.trait_overridden.insert(m);
            }
        }
    }
}

/// Whether trait `t` or a base class of it declares a method named as its method `m` with more
/// value parameters, the erased signature `m` may get with the values it takes.
fn longer_overload(l: &mut Lower, t: SymbolId, m: SymbolId) -> bool {
    let name = l.u.symbol(m).name.clone();
    let arity = |l: &mut Lower, s: SymbolId| {
        let info = l.u.info(s);
        l.u.param_clauses(info).iter().map(|(_, ps)| ps.len()).sum::<usize>()
    };
    let own = arity(l, m);
    for base in l.u.linearization(t) {
        for other in l.u.decls_named(base, name.as_str()) {
            if other != m && l.u.symbol(other).kind == Kind::Def && arity(l, other) > own {
                return true;
            }
        }
    }
    false
}

/// Whether a member of class `class` or of a base class before the owner of method `m` in its
/// linearization overrides `m`.
fn overridden_in(l: &mut Lower, class: SymbolId, m: SymbolId) -> bool {
    let bases = l.u.linearization(class);
    let Some(at) = bases.iter().position(|&b| Some(b) == l.u.symbol(m).owner) else { return false };
    let (name, site) = (l.u.symbol(m).name.clone(), l.u.this_type(class));
    for &base in &bases[..at] {
        for other in l.u.decls_named(base, name.as_str()) {
            let member = matches!(l.u.symbol(other).kind, Kind::Def | Kind::Val) && !has(l.u, other, PRIVATE);
            if member && matching(l, site, other, m) {
                return true;
            }
        }
    }
    false
}

/// Whether `t` selects a member of `super`.
pub fn on_super(l: &Lower, t: TNodeId) -> bool {
    let Tree::Select { qualifier, .. } = *l.tpd.tree(t) else { return false };
    matches!(l.tpd.tree(qualifier), Tree::Super { .. })
}
