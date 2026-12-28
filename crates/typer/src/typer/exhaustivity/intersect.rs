// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/patmat/Space.scala
//! The intersection of two spaces and the subtyping of their types (dotty's `intersect`,
//! `intersectUnrelatedAtomicTypes` and `isSubType`).

use super::space::{Prod, Space};
use super::{Exhaustivity, Res, Unsupported};
use crate::typer::Typer;
use tasty::{Type, TypeId};

impl Exhaustivity {
    /// The values both in `a` and in `b` (dotty's `intersect`): a union by its operands, two
    /// related types or a type and a related extractor pattern by the narrower, two extractor
    /// patterns of the same `unapply` by their arguments, empty if one argument pair shares no
    /// value; unrelated ones as `intersect_unrelated`.
    pub fn intersect(&mut self, t: &mut Typer<'_>, a: &Space, b: &Space) -> Res<Space> {
        self.step()?;
        Ok(match (a, b) {
            (Space::Empty, _) | (_, Space::Empty) => Space::Empty,
            (_, Space::Or(ss)) => self.intersect_each(t, ss, |e, t, s| e.intersect(t, a, s))?,
            (Space::Or(ss), _) => self.intersect_each(t, ss, |e, t, s| e.intersect(t, s, b))?,
            (&Space::Typ(tp1, _), &Space::Typ(tp2, _)) => match self.narrower(t, tp1, tp2)? {
                Some(true) => a.clone(),
                Some(false) => b.clone(),
                None => intersect_unrelated(t, tp1, tp2, a),
            },
            (&Space::Typ(tp1, _), Space::Prod(p)) => match self.narrower(t, p.tpe, tp1)? {
                Some(true) => b.clone(),
                Some(false) => a.clone(),
                None => intersect_unrelated(t, tp1, p.tpe, b),
            },
            (Space::Prod(p), &Space::Typ(tp2, _)) => match self.narrower(t, p.tpe, tp2)? {
                Some(_) => a.clone(),
                None => intersect_unrelated(t, p.tpe, tp2, a),
            },
            (Space::Prod(p1), Space::Prod(p2)) => self.intersect_products(t, p1, p2)?,
        })
    }

    /// The values of extractor patterns `p1` and `p2`: by their arguments if they have the same
    /// `unapply`, empty if one pair of arguments shares no value.
    fn intersect_products(&mut self, t: &mut Typer<'_>, p1: &Prod, p2: &Prod) -> Res<Space> {
        if p1.fun != p2.fun || p1.args.len() != p2.args.len() {
            return Ok(intersect_unrelated(t, p1.tpe, p2.tpe, &Space::Prod(p1.clone())));
        }
        let mut args = Vec::new();
        for (x, y) in p1.args.iter().zip(&p2.args) {
            let arg = self.intersect(t, x, y)?;
            if self.simplify(t, &arg)? == Space::Empty {
                return Ok(Space::Empty);
            }
            args.push(arg);
        }
        Ok(Space::Prod(Prod { tpe: p1.tpe, fun: p1.fun, args }))
    }

    /// The union of `f` of each of `ss`, without the empty ones.
    fn intersect_each(
        &mut self,
        t: &mut Typer<'_>,
        ss: &[Space],
        mut f: impl FnMut(&mut Self, &mut Typer<'_>, &Space) -> Res<Space>,
    ) -> Res<Space> {
        let mut out = Vec::new();
        for s in ss {
            let s = f(self, t, s)?;
            if s != Space::Empty {
                out.push(s);
            }
        }
        Ok(Space::Or(out))
    }

    /// Whether `tp1 <: tp2` (`Some(true)`, tried first) or `tp2 <: tp1` (`Some(false)`); none if
    /// neither. Refuses what `is_sub` refuses in the first test unless the second holds.
    fn narrower(&self, t: &mut Typer<'_>, tp1: TypeId, tp2: TypeId) -> Res<Option<bool>> {
        let first = self.is_sub(t, tp1, tp2);
        if let Ok(true) = first {
            return Ok(Some(true));
        }
        if self.is_sub(t, tp2, tp1)? {
            return Ok(Some(false));
        }
        first.map(|_| None)
    }

    /// Whether `a <: b` (dotty's `isSubType`); without explicit nulls, the constant type of `null`
    /// only below itself, as the spaces of types hold no `null`, and only `Null` below it. For
    /// the exhaustivity check, refuses when the class of `a` derives from class type `b` but `a`
    /// is not found below `b`, as `HK[F]` of `case class HK[F[_]](f: F[Int])` and its pattern
    /// `HK(_)`.
    pub fn is_sub(&self, t: &mut Typer<'_>, a: TypeId, b: TypeId) -> Res<bool> {
        if !t.explicit_nulls && is_null_constant(t, a) {
            return Ok(is_null_constant(t, b));
        }
        if !t.explicit_nulls && is_null_constant(t, b) {
            return Ok(is_null_type(t, a));
        }
        if t.u.is_subtype(a, b) {
            return Ok(true);
        }
        let singleton = t.is_term_ref(b) || matches!(t.u.ty(b), Type::Constant(..) | Type::Str(_));
        if self.reachability || singleton {
            return Ok(false);
        }
        match (t.u.class_symbol(a), t.u.class_symbol(b)) {
            (Some(ca), Some(cb)) if t.u.derives_from(ca, cb) => Err(Unsupported),
            _ => Ok(false),
        }
    }
}

/// The values of unrelated types `tp1` and `tp2` as space `sp` of one of them (dotty's
/// `intersectUnrelatedAtomicTypes`): empty if one is the type of `null` (without explicit nulls)
/// or the two are provably disjoint, but not for two numeric value classes or a primitive and
/// its box; else `sp` of their intersection.
fn intersect_unrelated(t: &mut Typer<'_>, tp1: TypeId, tp2: TypeId, sp: &Space) -> Space {
    if !t.explicit_nulls && (is_null_type(t, tp1) || is_null_type(t, tp2)) {
        return Space::Empty;
    }
    if !t.may_equal_primitive(tp1, tp2) && t.u.provably_disjoint(tp1, tp2) {
        return Space::Empty;
    }
    let both = t.u.intern_type(Type::And(tp1, tp2));
    match sp {
        Space::Prod(p) => Space::Prod(Prod { tpe: both, ..p.clone() }),
        &Space::Typ(_, decomposed) => Space::Typ(both, decomposed),
        _ => sp.clone(),
    }
}

/// Whether `tp` is the type of `null` (dotty's `isNullType`).
pub fn is_null_type(t: &mut Typer<'_>, tp: TypeId) -> bool {
    let widened = t.u.widen(tp);
    let null = t.u.defn().null;
    is_null_constant(t, tp) || t.u.class_symbol(widened) == Some(null)
}

/// Whether `tp` is the constant type of `null`.
pub fn is_null_constant(t: &mut Typer<'_>, tp: TypeId) -> bool {
    matches!(t.u.ty(tp), Type::Constant(tasty::tags::NULLconst, _))
}
