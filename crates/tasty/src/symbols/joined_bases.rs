// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Base types that several parents of a class give a base class, intersected (dotty's
//! `baseTypeOf` folding the parents with `&`, `glbArgs`), and the arguments merged base types
//! give type parameters (`argForParam`).

use super::{SymbolId, Universe};
use crate::tags::{CONTRAVARIANT, COVARIANT};
use crate::types::{Type, TypeId};

impl Universe {
    /// The base types `x` and `y` of the parts of intersection (`and`) or union `t`, or of two
    /// parents of class type `t`, merged by `glb` or `lub`; while that merge is in progress, `x`
    /// of an intersection, else `None`; the cut is counted, and for a class of the sources being
    /// compiled `base` is kept for `take_cyclic_base_class`.
    pub fn merged_bases(
        &mut self,
        t: TypeId,
        base: SymbolId,
        (x, y): (TypeId, TypeId),
        and: bool,
    ) -> Option<TypeId> {
        if x == y {
            return Some(x);
        }
        if !self.merging_bases.insert((t, base)) {
            self.budgets.base_type_cuts += 1;
            let connective = matches!(self.ty(t), Type::And(..) | Type::Or(..));
            if !connective && self.class_symbol(t).is_some_and(|c| self.symbol(c).tree.is_none()) {
                self.cyclic_base_class.get_or_insert(base);
            }
            return and.then_some(x);
        }
        let merged = if and { self.glb(x, y) } else { self.lub(x, y) };
        self.merging_bases.remove(&(t, base));
        Some(merged)
    }

    /// Takes the base class whose type a class's parents needed to compute that very type, if
    /// any since the last call (dotty's `CyclicReference` of `baseTypeOf`).
    pub fn take_cyclic_base_class(&mut self) -> Option<SymbolId> {
        self.cyclic_base_class.take()
    }

    /// Base types `a` and `b` of class `base` intersected, argument by argument as their
    /// parameters' variances allow; `None` if an invariant argument differs.
    pub fn joined_base_type(&mut self, base: SymbolId, a: TypeId, b: TypeId) -> Option<TypeId> {
        let (Some((tycon, xs)), Some((_, ys))) = (self.applied(a), self.applied(b)) else {
            return (a == b).then_some(a);
        };
        let (xs, ys) = (xs.to_vec(), ys.to_vec());
        let params = self.type_params(base);
        let mut args = Vec::with_capacity(xs.len());
        for ((x, y), p) in xs.into_iter().zip(ys).zip(params) {
            let flags = self.symbol(p).flags;
            let (co, contra) = (flags.has(COVARIANT), flags.has(CONTRAVARIANT));
            let below = x == y || self.is_subtype(x, y);
            let above = x == y || self.is_subtype(y, x);
            args.push(match (below, above) {
                (true, true) => x,
                _ if !co && !contra => return None,
                (true, false) | (false, true) if co == below => x,
                (true, false) | (false, true) => y,
                _ if co => self.intern_type(Type::And(x, y)),
                _ => self.intern_type(Type::Or(x, y, true)),
            });
        }
        Some(self.intern_applied(tycon, &args))
    }

    /// Determines the argument base type `base` gives the parameter at `index` of `variance`,
    /// a wildcard's bounds among them (dotty's `argForParam`). Of an intersection or a union of
    /// base types, the parts' arguments are merged: `&` for a covariant parameter of an
    /// intersection or a contravariant one of a union, else `|`; an invariant parameter takes
    /// bounds, `? >: T | Int <: T & Int` for `Inv[T] & Inv[Int]`; a part's wildcard is the
    /// parameter selected on that part; arguments with type variables merged unsimplified.
    pub fn merged_base_arg(&mut self, base: TypeId, index: usize, variance: i32) -> Option<TypeId> {
        let (a, b, and) = match *self.ty(base) {
            Type::And(a, b) => (a, b, true),
            Type::Or(a, b, _) => (a, b, false),
            _ => return self.applied(base)?.1.get(index).copied(),
        };
        let (x, y) = (self.part_arg(a, index, variance)?, self.part_arg(b, index, variance)?);
        if x == y {
            return Some(x);
        }
        let meet = and == (variance >= 0);
        if self.has_var(x) || self.has_var(y) {
            return Some(self.merged_with_vars(x, y, variance, meet));
        }
        Some(match (self.bounds(x), self.bounds(y)) {
            (None, None) if variance != 0 && meet => self.glb(x, y),
            (None, None) if variance != 0 => self.lub(x, y),
            (xb, yb) => self.merged_bounds(xb.unwrap_or((x, x)), yb.unwrap_or((y, y)), meet),
        })
    }

    /// Merges arguments `x` and `y`, one of them with type variables, unsimplified: `x & y`
    /// (`meet`) or `x | y`, or for an invariant parameter or a wildcard the bounds
    /// `? >: lo1 | lo2 <: hi1 & hi2` (`meet`) or `? >: lo1 & lo2 <: hi1 | hi2`.
    fn merged_with_vars(&mut self, x: TypeId, y: TypeId, variance: i32, meet: bool) -> TypeId {
        let connect = |u: &mut Self, a: TypeId, b: TypeId, and: bool| {
            u.intern_type(if and { Type::And(a, b) } else { Type::Or(a, b, true) })
        };
        let (xb, yb) = (self.bounds(x), self.bounds(y));
        if variance != 0 && xb.is_none() && yb.is_none() {
            return connect(self, x, y, meet);
        }
        let ((lo1, hi1), (lo2, hi2)) = (xb.unwrap_or((x, x)), yb.unwrap_or((y, y)));
        let lo = connect(self, lo1, lo2, !meet);
        let hi = connect(self, hi1, hi2, meet);
        self.intern_type(Type::Bounds(lo, hi))
    }

    /// Determines the arguments intersection or union `base` gives the type parameters of class
    /// `c`, by `merged_base_arg`; `None` if one has none.
    pub fn merged_base_args(&mut self, c: SymbolId, base: TypeId) -> Option<Vec<TypeId>> {
        let params = self.type_params(c);
        params
            .iter()
            .enumerate()
            .map(|(i, &p)| self.merged_base_arg(base, i, self.symbol(p).variance()))
            .collect()
    }

    /// The argument part `part` of a merged base type gives: a merged one for a nested
    /// intersection or union, the parameter selected on `part` for a wildcard (dotty's
    /// `TypeRef(pre, tparam)`).
    fn part_arg(&mut self, part: TypeId, index: usize, variance: i32) -> Option<TypeId> {
        let arg = self.merged_base_arg(part, index, variance)?;
        if matches!(self.ty(part), Type::And(..) | Type::Or(..)) || self.bounds(arg).is_none() {
            return Some(arg);
        }
        let tycon = self.applied(part)?.0;
        let class = self.class_symbol(tycon)?;
        let param = *self.type_params(class).get(index)?;
        Some(self.intern_type(Type::Sym(Some(part), param)))
    }

    /// The bounds `x & y` (`meet`) or `x | y` of two type bounds, one of them if it contains or is
    /// contained in the other (dotty's `TypeBounds.&` and `TypeBounds.|`).
    fn merged_bounds(
        &mut self,
        (lo1, hi1): (TypeId, TypeId),
        (lo2, hi2): (TypeId, TypeId),
        meet: bool,
    ) -> TypeId {
        let first_inside = self.is_subtype(lo2, lo1) && self.is_subtype(hi1, hi2);
        let second_inside = self.is_subtype(lo1, lo2) && self.is_subtype(hi2, hi1);
        let (lo, hi) = match (meet, first_inside, second_inside) {
            (true, _, true) => (lo2, hi2),
            (true, true, _) | (false, _, true) => (lo1, hi1),
            (false, true, _) => (lo2, hi2),
            (true, ..) => (self.lub(lo1, lo2), self.glb(hi1, hi2)),
            (false, ..) => (self.glb(lo1, lo2), self.lub(hi1, hi2)),
        };
        self.intern_type(Type::Bounds(lo, hi))
    }
}
