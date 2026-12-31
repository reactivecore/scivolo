// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The symbols a type is built from, which the divergence check compares (dotty's
//! `coveringSet` and its `CoveringSetAccumulator`).

use super::super::Refusal;
use super::super::type_ops::TypeOps;
use super::measures::{OUTSIDE, Walk, alias_of, parts, zonked_bounds};
use crate::defn::MATCH_CASE;
use tasty::{SymbolId, Type, TypeId, Universe};

/// The parts a covering set folds over, and the symbol it adds.
type Fold = (Vec<TypeId>, Option<SymbolId>);

/// Adds the symbols `tpe` is built from to `cs`, those of the prefixes of references to symbols
/// that are not static included (dotty's `StopAt.Static`), and those of the bounds of the type
/// lambda parameters `tpe` refers to.
pub fn cover(
    ty: &mut TypeOps<'_>,
    cs: &mut Vec<SymbolId>,
    tpe: TypeId,
    walk: &mut Walk,
) -> Result<(), Refusal> {
    if walk.types.contains(&tpe) {
        return Ok(());
    }
    walk.types.push(tpe);
    if let Some(d) = alias_of(ty.u, tpe) {
        return cover(ty, cs, d, walk);
    }
    let (fold, own) = match *ty.u.ty(tpe) {
        Type::Var(v) => (zonked_bounds(ty, v).to_vec(), None),
        Type::Param(b, i) if let Some(bounds) = walk.param_bounds(ty.u, b, i) => (vec![bounds], None),
        _ => match folded(ty.u, tpe)? {
            Some(folded) => folded,
            None => return Ok(()),
        },
    };
    let own = match own {
        Some(s) if ty.u.symbol(s).kind == tasty::Kind::Param => {
            let info = ty.u.info(s);
            underlying_type_symbol(ty.u, info)
        }
        _ => own,
    };
    cs.extend(own);
    let entered = walk.enter(ty.u, tpe);
    for p in fold {
        cover(ty, cs, p, walk)?;
    }
    walk.leave(entered);
    Ok(())
}

/// The parts `cover` folds over for `t`, not a type variable, and the symbol it adds, none for a
/// member only a refinement declares, as `x.Q` of `x: S { type Q }`; `None` for `Any` and `Nothing`.
fn folded(u: &mut Universe, t: TypeId) -> Result<Option<Fold>, Refusal> {
    let b = u.defn();
    if let Some(p) = u.package_of(t) {
        return Ok(Some((Vec::new(), Some(p))));
    }
    let ty = *u.ty(t);
    Ok(Some(match ty {
        Type::TypeRef(p, _) if u.resolve_ref(t).is_none() => (vec![p], None),
        Type::Applied(c, args) => ([&[c][..], u.types_of(args)].concat(), type_symbol(u, c)),
        Type::Refined(p, _, i) => (vec![p, i], type_symbol(u, p)),
        Type::MatchCase(p, b) => {
            let class = u.class_ref(MATCH_CASE);
            (vec![p, b], u.class_symbol(class))
        }
        Type::Sym(..) | Type::TypeRef(..) | Type::TermRef(..) => {
            let (p, s) = match ty {
                Type::Sym(p, s) => (p, s),
                Type::TypeRef(p, _) | Type::TermRef(p, _) => (Some(p), u.resolve_ref(t).ok_or(OUTSIDE)?),
                _ => return Err(OUTSIDE),
            };
            if s == b.any || s == b.nothing {
                return Ok(None);
            }
            let own = (u.symbol(s).is_class() || !u.is_type_symbol(s)).then_some(s);
            (p.filter(|_| !u.is_static_symbol(s)).into_iter().collect(), own)
        }
        Type::This(c) => (Vec::new(), type_symbol(u, c)),
        _ => (parts(u, t)?, None),
    }))
}

/// The type symbol of `t`: the symbol of a type reference, else that of the type `t` stands for
/// (dotty's `typeSymbol`); `None` for a union, a lambda or a type of no symbol.
fn underlying_type_symbol(u: &mut Universe, t: TypeId) -> Option<SymbolId> {
    match *u.ty(t) {
        Type::TypeRef(..) => u.resolve_ref(t),
        Type::Sym(_, s) if u.is_type_symbol(s) => Some(s),
        Type::Sym(_, s) => {
            let info = u.info(s);
            underlying_type_symbol(u, info)
        }
        Type::Applied(c, _) => underlying_type_symbol(u, c),
        Type::Annotated(r, _) | Type::Refined(r, ..) | Type::ByName(r) | Type::Skolem(_, r) => {
            underlying_type_symbol(u, r)
        }
        _ => u.class_symbol(t),
    }
}

/// The symbol a reference or applied type refers to.
fn type_symbol(u: &mut Universe, t: TypeId) -> Option<SymbolId> {
    match *u.ty(t) {
        Type::Sym(_, s) => Some(s),
        Type::TypeRef(..) => u.resolve_ref(t),
        Type::Applied(c, _) => type_symbol(u, c),
        _ => u.class_symbol(t),
    }
}
