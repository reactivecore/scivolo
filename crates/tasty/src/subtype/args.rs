// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//! Arguments of applied types compared at their places (dotty's `isSubArgs`).

use super::Cmp;
use crate::types::{Type, TypeId};
use crate::{ANY, NOTHING, SymbolId};

impl Cmp<'_> {
    /// Whether each of `args1` conforms to the argument of `args2` at its place, by the
    /// variance of the parameter there; a wildcard of `args1` narrowed by the bounds of its
    /// parameter among `tparams`.
    pub fn sub_args(
        &mut self,
        args1: &[TypeId],
        args2: &[TypeId],
        variances: &[i8],
        tparams: &[SymbolId],
    ) -> bool {
        let tparams = if tparams.len() == args2.len() { tparams } else { &[] };
        let approx = std::mem::take(&mut self.approx);
        let root = self.left_root;
        let uncaptured = self.in_args && !self.assumes_params && self.vars.uncaptured_in_args();
        let in_args = std::mem::replace(&mut self.in_args, true);
        let result = args1.len() == args2.len()
            && (0..args1.len()).all(|i| {
                let variance = variances.get(i).copied().unwrap_or(0);
                let (bounds, captured) = match tparams.get(i) {
                    Some(&p) if self.written_bounds(args1[i]).is_some() => {
                        self.left_root = root;
                        (self.param_bounds(p, tparams, args2), self.captured_param(p, args1))
                    }
                    _ => (None, None),
                };
                let captures = tparams.get(i).is_some() && self.u.captures_wildcards();
                self.left_root = Some(args1[i]);
                if uncaptured
                    && !captures
                    && captured.is_none()
                    && let Some(&p) = tparams.get(i)
                    && self.written_bounds(args1[i]).is_some()
                    && let Some(bounds) = bounds.or_else(|| self.absent_bounds(p))
                {
                    return self.uncaptured_sub_arg(args1[i], args2[i], variance, bounds);
                }
                self.sub_arg(args1[i], args2[i], variance, bounds, (captures, captured))
            });
        (self.approx, self.left_root, self.in_args) = (approx, root, in_args);
        result
    }

    /// Whether argument `x` conforms to `y` at a place of `variance`, each compared as a fresh
    /// comparison; a wildcard `x` against a wildcard `y` within the bounds of the parameter, which
    /// replace a bound taken to fit any type; a wildcard `x` against a type `y` by its bounds, at an
    /// invariant place only if `captures` and its capture lies within its bounds and `y`'s, else as
    /// `captured`, its parameter selected on the left-hand type (dotty's `compareCaptured`).
    pub fn sub_arg(
        &mut self,
        x: TypeId,
        y: TypeId,
        variance: i8,
        bounds: Option<(TypeId, TypeId)>,
        (captures, captured): (bool, Option<TypeId>),
    ) -> bool {
        match (self.written_bounds(x), self.written_bounds(y)) {
            (Some(b1), Some((lo2, hi2))) => {
                let bounds = bounds.or(self.assumes_params.then_some((NOTHING, ANY)));
                let (lo1, hi1) = bounds.map_or(b1, |b| self.and_bounds(b1, b));
                self.recur(lo2, lo1) && self.recur(hi1, hi2)
            }
            (None, Some((lo2, hi2))) => self.recur(lo2, x) && self.recur(x, hi2),
            (Some(b1), None) => {
                let (lo1, hi1) = bounds.map_or(b1, |b| self.and_bounds(b1, b));
                let by_bounds = match variance {
                    1 => self.recur(hi1, y),
                    -1 => self.recur(y, lo1),
                    _ => captures && self.recur(y, lo1) && self.recur(hi1, y),
                };
                by_bounds || captured.is_some_and(|c| self.sub_arg(c, y, variance, None, (false, None)))
            }
            (None, None) => match variance {
                1 => self.recur(x, y),
                -1 => self.recur_fresh(y, x),
                _ => self.same_instantiated(x, y) || self.recur_fresh(y, x) && self.recur(x, y),
            },
        }
    }

    /// Selects type parameter `p` on the left-hand type of the comparison if its wildcards are captured
    /// (`has_captures`) and its type has `p`'s class as a base class with the arguments `args`, as `streams.S` of
    /// `streams: Streams[? >: T]` (dotty's `compareCaptured` on `leftRoot`).
    fn captured_param(&mut self, p: SymbolId, args: &[TypeId]) -> Option<TypeId> {
        let root = self.left_root.filter(|&r| self.has_captures(r))?;
        let class = self.u.symbol(p).owner?;
        let widened = self.u.widen(root);
        let base = self.u.base_type(widened, class)?;
        if self.u.applied(base).is_none_or(|(_, own)| own != args) {
            return None;
        }
        Some(self.u.intern_type(Type::Sym(Some(root), p)))
    }

    /// Tells whether `x` and `y` are equal, each instantiated type variable replaced by its instance:
    /// classes and their arguments compared up to the first difference.
    fn same_instantiated(&mut self, x: TypeId, y: TypeId) -> bool {
        if x == y {
            return true;
        }
        match (self.u.class_args(x), self.u.class_args(y)) {
            (Some((c1, args1)), Some((c2, args2))) => {
                let n = self.u.types_of(args1).len();
                c1 == c2
                    && n == self.u.types_of(args2).len()
                    && (0..n)
                        .all(|i| self.same_instantiated(self.u.types_of(args1)[i], self.u.types_of(args2)[i]))
            }
            (Some(_), None) if self.is_never_applied(y) => false,
            (None, Some(_)) if self.is_never_applied(x) => false,
            _ => self.instantiated(x) == self.instantiated(y),
        }
    }

    /// Tells whether `t` is a wildcard or a class without arguments, also with its type variables
    /// replaced.
    fn is_never_applied(&self, t: TypeId) -> bool {
        matches!(self.u.ty(t), Type::Wildcard(_)) || self.u.is_class_by_path(t)
    }

    /// Replaces in `t` each instantiated type variable by its instance.
    pub fn instantiated(&mut self, t: TypeId) -> TypeId {
        let vars = &*self.vars;
        self.u.map_type(t, &mut |u, part| {
            let mut inst = vars.instance(u.var(part)?)?;
            while let Some(next) = u.var(inst).and_then(|w| vars.instance(w)) {
                inst = next;
            }
            Some(inst)
        })
    }

    /// The bounds of type parameter `p` with the parameters `tparams` replaced by `args`
    /// (dotty's `paramBounds`), a bound that is a parameter whose argument is a wildcard by that
    /// wildcard's bound; `None` if they are empty or refer to a wildcard argument otherwise.
    fn param_bounds(
        &mut self,
        p: SymbolId,
        tparams: &[SymbolId],
        args: &[TypeId],
    ) -> Option<(TypeId, TypeId)> {
        let info = self.u.info(p);
        let (lo, hi) = self.u.bounds(info)?;
        if lo == NOTHING && hi == ANY {
            return None;
        }
        let class = self.u.symbol(p).owner;
        let arg_of = |u: &mut crate::Universe, x: TypeId| match u.class_param(x) {
            Some((owner, i)) if Some(owner) == class && i < tparams.len() => u.bounds(args[i]),
            _ => None,
        };
        let lo = arg_of(self.u, lo).map_or(lo, |(l, _)| l);
        let hi = arg_of(self.u, hi).map_or(hi, |(_, h)| h);
        let mut wild = false;
        let mut subst = |t: TypeId, u: &mut crate::Universe| {
            u.map_type(t, &mut |u, x| match u.class_param(x) {
                Some((owner, i)) if Some(owner) == class && i < tparams.len() => {
                    let arg = args[i];
                    wild |= matches!(u.ty(arg), Type::Bounds(..) | Type::Wildcard(_));
                    Some(arg)
                }
                _ => None,
            })
        };
        let bounds = (subst(lo, self.u), subst(hi, self.u));
        (!wild).then_some(bounds)
    }

    /// The intersection of bounds `a` and `b` (dotty's `TypeBounds.&`).
    fn and_bounds(&mut self, (lo1, hi1): (TypeId, TypeId), (lo2, hi2): (TypeId, TypeId)) -> (TypeId, TypeId) {
        if self.recur_frozen(lo1, lo2) && self.recur_frozen(hi2, hi1) {
            return (lo2, hi2);
        }
        if self.recur_frozen(lo2, lo1) && self.recur_frozen(hi1, hi2) {
            return (lo1, hi1);
        }
        (self.lub(lo1, lo2), self.glb(hi1, hi2))
    }

    /// The bounds of a `?` argument, annotated or not; a `Wildcard` compares as a type.
    pub fn written_bounds(&mut self, t: TypeId) -> Option<(TypeId, TypeId)> {
        match *self.u.ty(t) {
            Type::Bounds(lo, hi) => Some((lo, hi)),
            Type::Annotated(b, _) => self.written_bounds(b),
            _ => None,
        }
    }

    /// The bounds of a wildcard argument, annotated or not.
    pub fn arg_bounds(&mut self, t: TypeId) -> Option<(TypeId, TypeId)> {
        match *self.u.ty(t) {
            Type::Bounds(lo, hi) => Some((lo, hi)),
            Type::Wildcard(None) => Some((NOTHING, ANY)),
            Type::Wildcard(Some(b)) | Type::Annotated(b, _) => self.arg_bounds(b),
            _ => None,
        }
    }
}
