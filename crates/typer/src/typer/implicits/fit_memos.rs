// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Which implicits cannot fit a type without type variables, remembered per run (dotty's
//! `eligibleCache` of `ContextualImplicits` and `eligible` of `OfTypeImplicits`).

use super::super::Typer;
use super::prefilter::cannot_fit;
use rustc_hash::FxHashMap;
use tasty::{SymbolId, TypeId};

/// The answers of `cannot_fit` for expected types without type variables.
#[derive(Default)]
pub struct FitMemos {
    /// Whether a type has no type variable, instantiated or not.
    ground: FxHashMap<TypeId, bool>,
    /// Whether implicit `.0` cannot fit type `.1`.
    misfits: FxHashMap<(SymbolId, TypeId), bool>,
}

/// Tells whether the value of implicit `sym` cannot conform to `pt` (`cannot_fit`), remembered
/// when `pt` has no type variable, whose instance a later attempt may undo.
pub fn cannot_fit_memoized(t: &mut Typer<'_>, sym: SymbolId, pt: TypeId) -> bool {
    if !is_ground(t, pt) {
        return cannot_fit(t, sym, pt);
    }
    if let Some(&misfit) = t.fit_memos.misfits.get(&(sym, pt)) {
        return misfit;
    }
    let misfit = cannot_fit(t, sym, pt);
    t.fit_memos.misfits.insert((sym, pt), misfit);
    misfit
}

/// Tells whether `pt` has no type variable.
fn is_ground(t: &mut Typer<'_>, pt: TypeId) -> bool {
    if let Some(&ground) = t.fit_memos.ground.get(&pt) {
        return ground;
    }
    let mut ground = true;
    t.u.map_type(pt, &mut |u, part| {
        ground &= u.var(part).is_none();
        None
    });
    t.fit_memos.ground.insert(pt, ground);
    ground
}
