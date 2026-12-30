// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! The implicits remembered per run: which cannot fit an expected type, by what `cannot_fit`
//! reads of it (dotty's `eligibleCache` of `ContextualImplicits` and `eligible` of
//! `OfTypeImplicits`), and those of packages, classes, imports and views.

use super::super::Typer;
use super::candidates::Candidate;
use super::eligibility::cannot_fit;
use rustc_hash::FxHashMap;
use tasty::{NameId, SymbolId, TypeId, TypeVars};

/// The implicits found per package, class, import and view, and which cannot fit expected types.
#[derive(Default)]
pub struct ImplicitMemos {
    /// The implicit members of the unit's package objects in each package, once asked for.
    pub packages: FxHashMap<SymbolId, Vec<(SymbolId, SymbolId)>>,
    /// The implicit members of each class, the private ones it declares too if `.1`, once seen
    /// from classes whose completion has ended.
    pub members: FxHashMap<(SymbolId, bool), Vec<SymbolId>>,
    /// The implicits each import makes visible, by import index, once seen from classes whose
    /// completion has ended (dotty's `ImportInfo.importedImplicits`).
    pub imported: FxHashMap<usize, Vec<Candidate>>,
    /// Whether conversion method `.0` cannot take an argument of type `.1` by their classes, once
    /// asked for (dotty's `eligibleCache` of a view).
    pub view_params: FxHashMap<(SymbolId, TypeId), bool>,
    /// Whether a conversion method gives a class without a member of a name (`gives_other_member`).
    pub view_results: FxHashMap<(SymbolId, NameId), bool>,
    /// The answers of `cannot_fit` by implicit and expected type.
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
    let Some(key) = fit_key(t, pt).map(|k| (sym, k)) else { return cannot_fit(t, sym, pt) };
    if let Some(&misfit) = t.implicit_memos.misfits.get(&key) {
        return misfit;
    }
    let misfit = cannot_fit(t, sym, pt);
    t.implicit_memos.misfits.insert(key, misfit);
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
