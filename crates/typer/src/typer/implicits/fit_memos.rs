// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Which implicits cannot fit an expected type, remembered per run by what `cannot_fit` reads of
//! it (dotty's `eligibleCache` of `ContextualImplicits` and `eligible` of `OfTypeImplicits`).

use super::super::Typer;
use super::prefilter::cannot_fit;
use rustc_hash::FxHashMap;
use tasty::{SymbolId, TypeId, TypeVars};

/// The answers of `cannot_fit` by implicit and expected type.
#[derive(Default)]
pub struct FitMemos {
    misfits: FxHashMap<(SymbolId, FitKey), bool>,
}

/// What `cannot_fit` reads of an expected type: its type constructor after aliases, and each
/// type argument, a type variable by its state.
#[derive(Clone, PartialEq, Eq, Hash)]
struct FitKey {
    tycon: TypeId,
    args: Vec<FitArg>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum FitArg {
    /// An argument other than a type variable, nested type variables taken as unknown.
    Type(TypeId),
    /// A type variable with its lower and upper bounds.
    Open(TypeId, TypeId),
    /// An instantiated type variable.
    Instantiated,
}

/// Tells whether the value of implicit `sym` cannot conform to `pt` (`cannot_fit`), remembered
/// unless the type constructor of `pt` is a type variable.
pub fn cannot_fit_memoized(t: &mut Typer<'_>, sym: SymbolId, pt: TypeId) -> bool {
    let Some(key) = fit_key(t, pt) else { return cannot_fit(t, sym, pt) };
    if let Some(&misfit) = t.fit_memos.misfits.get(&(sym, key.clone())) {
        return misfit;
    }
    let misfit = cannot_fit(t, sym, pt);
    t.fit_memos.misfits.insert((sym, key), misfit);
    misfit
}

/// The key of `pt`; `None` if its type constructor after aliases is a type variable.
fn fit_key(t: &mut Typer<'_>, pt: TypeId) -> Option<FitKey> {
    let pt = t.u.dealias(pt);
    let (tycon, args) = t.u.applied(pt).map_or((pt, Vec::new()), |(tycon, args)| (tycon, args.to_vec()));
    if t.u.var(tycon).is_some() {
        return None;
    }
    let args = args
        .into_iter()
        .map(|a| match t.u.var(a) {
            None => FitArg::Type(a),
            Some(v) if t.constraint.instance(v).is_some() => FitArg::Instantiated,
            Some(v) => {
                let (lo, hi) = t.constraint.bounds(v);
                FitArg::Open(lo, hi)
            }
        })
        .collect();
    Some(FitKey { tycon, args })
}
