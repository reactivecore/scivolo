// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Whether trying a candidate would make the implicit search diverge (dotty's
//! `checkDivergence`).

use super::super::type_ops::TypeOps;
use super::super::{Refusal, Typer};
use super::candidates::Candidate;
use super::measures::Measure;
use super::search::ImplicitSearch;
use super::views::ViewProto;
use names::tpnme;
use tasty::{Binder, Type, TypeId, Universe};

/// The refusal of a divergence check that a conversion's prototype leaves open.
pub const THROUGH_CONVERSION: Refusal = Refusal::gap("divergence check through a conversion");

impl ImplicitSearch {
    /// Whether candidate `c` diverges: an equivalent candidate is open on a type no smaller built
    /// from the same symbols, and no by-name argument lies between to tie a knot.
    pub fn diverges(&self, t: &mut Typer<'_>, c: Candidate) -> Result<bool, Refusal> {
        let pt = self.pt;
        let mut below = self.by_name;
        let mut current: Option<Measure> = None;
        for i in (0..t.history.open.len()).rev() {
            let (cand, tp, tp_by_name, proto) = {
                let o = &t.history.open[i];
                (o.cand, o.pt, o.by_name, o.proto.clone())
            };
            if equivalent(t, cand, c) {
                if let Some(proto) = proto {
                    if below {
                        return Err(THROUGH_CONVERSION);
                    }
                    let cur = match current.clone() {
                        Some(m) => m,
                        None => Measure::of(&mut t.types(), pt)?,
                    };
                    current = Some(cur.clone());
                    if proto_diverges(t, &proto, &cur)? {
                        return Ok(true);
                    }
                    continue;
                }
                let mut ty = t.types();
                let (wild_tp, wild_pt) = (ty.wild_approx(tp), ty.wild_approx(pt));
                if below && ty.frozen_conforms(wild_tp, wild_pt) {
                    t.fully_defined_as(tp, true)?;
                    return Ok(false);
                }
                let prev = match t.history.open[i].measure.clone() {
                    Some(m) => m,
                    None => Measure::of(&mut t.types(), tp)?,
                };
                t.history.open[i].measure = Some(prev.clone());
                let mut ty = t.types();
                let cur = match current.clone() {
                    Some(m) => m,
                    None => Measure::of(&mut ty, pt)?,
                };
                current = Some(cur.clone());
                if prev.size <= cur.size
                    && prev.covering == cur.covering
                    && (prev.size < cur.size || frozen_same(&mut ty, wild_tp, wild_pt))
                {
                    return Ok(true);
                }
            }
            below |= tp_by_name;
        }
        Ok(false)
    }
}

/// Whether a search for a type measured `cur` diverges from an equivalent conversion open for a
/// member with prototype `proto`: that is smaller and built from the same symbols. Refused if
/// `proto` is not fully known, or is as large as `cur`, where dotty compares it with the type
/// searched for.
fn proto_diverges(t: &mut Typer<'_>, proto: &ViewProto, cur: &Measure) -> Result<bool, Refusal> {
    if !proto.complete {
        return Err(THROUGH_CONVERSION);
    }
    let (mut size, mut covering) = (0, Vec::new());
    for &part in &proto.parts {
        let m = Measure::of(&mut t.types(), part)?;
        size += m.size;
        covering.extend(m.covering);
    }
    covering.sort_unstable_by_key(|s| s.0);
    covering.dedup();
    if size > cur.size || covering != cur.covering {
        return Ok(false);
    }
    if size < cur.size { Ok(true) } else { Err(THROUGH_CONVERSION) }
}

fn frozen_same(ty: &mut TypeOps<'_>, a: TypeId, b: TypeId) -> bool {
    a == b || ty.frozen_conforms(a, b) && ty.frozen_conforms(b, a)
}

/// Whether `a` and `b` are the same reference, or siblings of the same type (dotty's
/// `equivalentCandidates`).
fn equivalent(t: &mut Typer<'_>, a: Candidate, b: Candidate) -> bool {
    if a == b {
        return true;
    }
    if t.u.symbol(a.sym).owner != t.u.symbol(b.sym).owner {
        return false;
    }
    let (ta, tb) = (t.types().ref_type(a.prefix, a.sym), t.types().ref_type(b.prefix, b.sym));
    let ta = t.method_info(ta).unwrap_or(ta);
    let tb = t.method_info(tb).unwrap_or(tb);
    !classes_differ(t.u, ta, tb) && same_signature(&mut t.types(), ta, tb)
}

/// Tells whether method or value types `a` and `b` have other clauses or, at one place of their
/// signatures, types of two classes, so that `same_signature` need not compare them.
fn classes_differ(u: &mut Universe, a: TypeId, b: TypeId) -> bool {
    let (pa, ra, pb, rb) = match (*u.ty(a), *u.ty(b)) {
        (
            Type::Poly { params: pa, result: ra, .. } | Type::Method { params: pa, result: ra, .. },
            Type::Poly { params: pb, result: rb, .. } | Type::Method { params: pb, result: rb, .. },
        ) => (pa, ra, pb, rb),
        (Type::Poly { .. } | Type::Method { .. }, _) | (_, Type::Poly { .. } | Type::Method { .. }) => {
            return true;
        }
        _ => return of_two_classes(u, a, b),
    };
    let n = u.params_of(pa).len();
    n != u.params_of(pb).len()
        || (0..n).any(|i| of_two_classes(u, u.params_of(pa)[i].1, u.params_of(pb)[i].1))
        || classes_differ(u, ra, rb)
}

/// Tells whether `a` and `b` are types of two classes, applied or not, that have no type in common:
/// not of a tuple's, as `(A, B)` is `A *: B *: EmptyTuple`.
fn of_two_classes(u: &mut Universe, a: TypeId, b: TypeId) -> bool {
    let class = |t| {
        let tycon = u.applied(t).map_or(t, |(tycon, _)| tycon);
        let class = u.sym_of(tycon).filter(|&s| u.is_class(s))?;
        (!u.symbol(class).name.starts_with(tpnme::TUPLE)).then_some(class)
    };
    matches!((class(a), class(b)), (Some(a), Some(b)) if a != b)
}

/// Whether method or value types `a` and `b` are the same, their parameters matched by position.
fn same_signature(ty: &mut TypeOps<'_>, a: TypeId, b: TypeId) -> bool {
    let (a, b) = (ty.zonk(a), ty.zonk(b));
    let sides = (*ty.u.ty(a), *ty.u.ty(b));
    let ((ba, pa, ra), (bb, pb, rb)) = match sides {
        (
            Type::Poly { binder: ba, params: pa, result: ra },
            Type::Poly { binder: bb, params: pb, result: rb },
        ) => ((ba, pa, ra), (bb, pb, rb)),
        (
            Type::Method { binder: ba, params: pa, result: ra, implicit: ia, .. },
            Type::Method { binder: bb, params: pb, result: rb, implicit: ib, .. },
        ) if ia == ib => ((ba, pa, ra), (bb, pb, rb)),
        (Type::Poly { .. } | Type::Method { .. }, _) | (_, Type::Poly { .. } | Type::Method { .. }) => {
            return false;
        }
        _ => return frozen_same(ty, a, b),
    };
    if ty.u.params_of(pa).len() != ty.u.params_of(pb).len() {
        return false;
    }
    for i in 0..ty.u.params_of(pa).len() {
        let (x, y) = (ty.u.params_of(pa)[i].1, ty.u.params_of(pb)[i].1);
        let y = rebound(ty.u, y, bb, ba);
        if !frozen_same(ty, x, y) {
            return false;
        }
    }
    let rb = rebound(ty.u, rb, bb, ba);
    same_signature(ty, ra, rb)
}

/// `x` with the parameters of binder `from` referring to those of `to`.
fn rebound(u: &mut tasty::Universe, x: TypeId, from: Binder, to: Binder) -> TypeId {
    u.map_type(x, &mut |u, part| {
        u.param_ref(part).filter(|&(b, _)| b == from).map(|(_, i)| u.intern_type(Type::Param(to, i)))
    })
}
