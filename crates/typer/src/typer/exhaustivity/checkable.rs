// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/patmat/Space.scala
//! Which selectors the exhaustivity check covers (dotty's `exhaustivityCheckable`,
//! `shouldCheckExamples`, `toUnderlying`).

use crate::tpd::TNodeId;
use crate::typer::Typer;
use tasty::tags::{CASE, COVARIANT, SEALED};
use tasty::{Kind, NOTHING, Type, TypeId};

/// The annotation `runtimeChecked` puts on a selector.
const RUNTIME_CHECKED: &str = "scala.annotation.internal.RuntimeChecked";
/// The class of generic tuples, which the check leaves out.
const GENERIC_TUPLE: &str = "scala.*:";
/// The class whose values `true` and `false` the check covers.
const BOOLEAN: &str = "scala.Boolean";

/// Whether the match on `sel` is checked for exhaustivity: its selector is neither `@unchecked`
/// nor `runtimeChecked`, and its type is sealed, a case class, `Boolean`, a union, an
/// intersection with one of them, or an abstract type bounded by one of them.
pub fn is_checked_selector(t: &mut Typer<'_>, sel: TNodeId) -> bool {
    if t.is_unchecked_selector(sel) {
        return false;
    }
    let tpe = t.tpd.tpe(sel);
    let tpe = t.zonk(tpe);
    let widened = t.u.widen(tpe);
    if t.without_annotation(tpe, RUNTIME_CHECKED) != tpe
        || t.without_annotation(widened, RUNTIME_CHECKED) != widened
    {
        return false;
    }
    is_checkable(t, widened)
}

/// Whether values of type `tp` are checked (dotty's `isCheckable`), a singleton type below an
/// annotation as its underlying type.
fn is_checkable(t: &mut Typer<'_>, tp: TypeId) -> bool {
    let tp = t.dealiased(tp);
    let tp = t.u.widen(tp);
    let tp = t.dealiased(tp);
    match *t.u.ty(tp) {
        Type::Or(..) => return true,
        Type::And(a, b) => return is_checkable(t, a) || is_checkable(t, b),
        _ => {}
    }
    if let Some((_, s)) =
        t.u.sym_ref(tp).filter(|&(_, s)| matches!(t.u.symbol(s).kind, Kind::Type | Kind::TypeParam))
    {
        let info = t.u.info(s);
        return matches!(t.u.bounds(info), Some((_, hi)) if hi != NOTHING && is_checkable(t, hi));
    }
    let (unrefined, _) = t.u.without_refinements(tp);
    let Some(cls) = t.u.class_symbol(unrefined) else { return false };
    let flags = t.u.symbol(cls).flags;
    if t.u.has_full_name(cls, GENERIC_TUPLE) {
        return false;
    }
    flags.has(SEALED) || flags.has(CASE) || t.u.has_full_name(cls, BOOLEAN) || t.u.is_java_enum(cls)
}

/// Determines the type of the values the match on `sel` checks (dotty's `toUnderlying`): an object,
/// enum case or constant by its singleton type, also of a `val c: 1`, another selector by its
/// widened type, without annotations.
pub fn selector_type(t: &mut Typer<'_>, sel: TNodeId) -> TypeId {
    let tpe = t.tpd.tpe(sel);
    let mut tpe = t.zonk(tpe);
    while !t.is_unique_value_ref(tpe) && !matches!(t.u.ty(tpe), Type::Constant(..) | Type::Str(_)) {
        let next = match *t.u.ty(tpe) {
            Type::Annotated(underlying, _) => Some(underlying),
            _ => t.u.by_name(tpe).or_else(|| t.u.widen_once(tpe)),
        };
        let Some(next) = next else { break };
        tpe = next;
    }
    t.dealiased(tpe)
}

/// Whether `tp` refers to a type parameter where it is not `covariant` (dotty's
/// `shouldCheckExamples`), as `T` in `Expr[T]` of an invariant `Expr`.
pub fn has_gadt_type_param(t: &mut Typer<'_>, tp: TypeId, covariant: bool) -> bool {
    match *t.u.ty(tp) {
        Type::Applied(tycon, args) => {
            let params = t.u.class_symbol(tycon).map(|c| t.u.type_params(c)).unwrap_or_default();
            let args = t.u.types_of(args).to_vec();
            if has_gadt_type_param(t, tycon, covariant) {
                return true;
            }
            args.into_iter().enumerate().any(|(i, a)| {
                let co = covariant && params.get(i).is_some_and(|&p| t.u.symbol(p).flags.has(COVARIANT));
                has_gadt_type_param(t, a, co)
            })
        }
        Type::Or(a, b, _) | Type::And(a, b) => {
            has_gadt_type_param(t, a, covariant) || has_gadt_type_param(t, b, covariant)
        }
        Type::Bounds(lo, hi) => has_gadt_type_param(t, lo, false) || has_gadt_type_param(t, hi, covariant),
        Type::Annotated(a, _) => has_gadt_type_param(t, a, covariant),
        Type::Param(..) => !covariant,
        Type::Sym(_, s) if t.u.symbol(s).kind == Kind::TypeParam => !covariant,
        Type::Sym(Some(p), _) => has_gadt_type_param(t, p, covariant),
        Type::Sym(None, _) | Type::Constant(..) | Type::Str(_) | Type::TermRef(..) | Type::This(_) => false,
        _ => t.u.any_part(tp, &mut |u, part| {
            matches!(u.ty(part), Type::Param(..))
                || matches!(*u.ty(part), Type::Sym(_, s) if u.symbol(s).kind == Kind::TypeParam)
        }),
    }
}
