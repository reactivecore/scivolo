// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Walking a type by its parts: the one table of the parts of each kind of type, searches and
//! variance folds over it. `map_type` and `approx::map_over` rebuild a type from its parts.

use super::{ParamList, Type, TypeId};
use crate::Universe;

/// How the variance of a type changes into one of its parts.
#[derive(Clone, Copy)]
enum At {
    Same,
    Negated,
    Invariant,
    /// A prefix, never contravariant (dotty's `applyToPrefix`).
    Prefix,
    /// The argument at an index of an applied type.
    Arg(usize),
}

impl Universe {
    /// Determines part `i` of `t` in written order, with its variance, without allocating: what
    /// `map_type` maps, so not an annotation.
    fn part(&self, t: TypeId, i: usize) -> Option<(TypeId, At)> {
        let one = |x, at| (i == 0).then_some((x, at));
        let two = |x, y| [(x, At::Same), (y, At::Same)].get(i).copied();
        match *self.ty(t) {
            Type::TypeRef(p, _) | Type::TermRef(p, _) | Type::Sym(Some(p), _) => one(p, At::Prefix),
            Type::Applied(tycon, args) => match i.checked_sub(1) {
                None => Some((tycon, At::Same)),
                Some(i) => self.types_of(args).get(i).map(|&a| (a, At::Arg(i))),
            },
            Type::Alias(x) => one(x, At::Invariant),
            Type::Bounds(lo, hi) if lo == hi => [(lo, At::Invariant), (hi, At::Invariant)].get(i).copied(),
            Type::Bounds(lo, hi) => [(lo, At::Negated), (hi, At::Same)].get(i).copied(),
            Type::And(a, b) | Type::Or(a, b, _) | Type::Refined(a, _, b) | Type::Super(a, b) => two(a, b),
            Type::This(x)
            | Type::Annotated(x, _)
            | Type::Flexible(x)
            | Type::ByName(x)
            | Type::Rec(_, x)
            | Type::Skolem(_, x)
            | Type::Wildcard(Some(x)) => one(x, At::Same),
            Type::Method { params, result, .. }
            | Type::Poly { params, result, .. }
            | Type::Lambda { params, result, .. } => self.binding_part(params, result, i),
            Type::Match { bound, scrutinee, cases } => match i {
                0 => Some((bound, At::Same)),
                1 => Some((scrutinee, At::Invariant)),
                _ => self.types_of(cases).get(i - 2).map(|&c| (c, At::Same)),
            },
            Type::MatchCase(pattern, body) => [(pattern, At::Invariant), (body, At::Same)].get(i).copied(),
            Type::NoPrefix
            | Type::Sym(None, _)
            | Type::Local(..)
            | Type::Package(_)
            | Type::PackageName(_)
            | Type::RecThis(_)
            | Type::Param(..)
            | Type::Constant(..)
            | Type::Str(_)
            | Type::Other(_)
            | Type::Var(_)
            | Type::Wildcard(None)
            | Type::Error => None,
        }
    }

    /// A parameter's type or bounds, contravariant but for the captures of a match type's case, or
    /// after the parameters the result.
    fn binding_part(&self, params: ParamList, result: TypeId, i: usize) -> Option<(TypeId, At)> {
        let params = self.params_of(params);
        match params.get(i) {
            Some(&(_, p)) if matches!(self.ty(result), Type::MatchCase(..)) => Some((p, At::Invariant)),
            Some(&(_, p)) => Some((p, At::Negated)),
            None => (i == params.len()).then_some((result, At::Same)),
        }
    }

    /// The parts of `t` in written order.
    pub fn parts(&self, t: TypeId) -> impl Iterator<Item = TypeId> + '_ {
        (0..).map_while(move |i| self.part(t, i).map(|(x, _)| x))
    }

    /// Determines whether `p` holds for `t` or a part of it, at any depth and outermost first,
    /// stopping at the first hit (dotty's `existsPart`, which leaves out the class of a `this`;
    /// here it is a part, as for `map_type`).
    pub fn any_part(&self, t: TypeId, p: &mut dyn FnMut(&Self, TypeId) -> bool) -> bool {
        p(self, t) || self.parts(t).any(|x| self.any_part(x, p))
    }

    /// Determines what `any_part` does for a `p` that resolves symbols; the parts after the
    /// first hit are not resolved.
    pub fn any_part_mut(&mut self, t: TypeId, p: &mut dyn FnMut(&mut Self, TypeId) -> bool) -> bool {
        if p(self, t) {
            return true;
        }
        let mut i = 0;
        while let Some((x, _)) = self.part(t, i) {
            if self.any_part_mut(x, p) {
                return true;
            }
            i += 1;
        }
        false
    }

    /// Calls `f` with `t` and its parts, at any depth and outermost first (dotty's `foreachPart`).
    pub fn for_each_part(&self, t: TypeId, f: &mut dyn FnMut(&Self, TypeId)) {
        self.any_part(t, &mut |u, x| {
            f(u, x);
            false
        });
    }

    /// Determines what `any_part` does, the references of the annotations in `t` among its parts as
    /// for `map_type`.
    pub fn any_mapped_part(&self, t: TypeId, p: &mut dyn FnMut(&Self, TypeId) -> bool) -> bool {
        self.any_part(t, &mut |u, x| {
            p(u, x) || u.types().annotation_refs(x).iter().any(|&r| u.any_mapped_part(r, p))
        })
    }

    /// The operands of the top-level unions (`or`) or intersections of `t`, from left to right: `A`,
    /// `B` and `C` of `A & (B & C)`; `t` alone if it is none (dotty's `orFactors`, `andFactors`).
    pub fn operands(&self, t: TypeId, or: bool) -> Vec<TypeId> {
        let (mut out, mut todo) = (Vec::new(), vec![t]);
        while let Some(t) = todo.pop() {
            match *self.ty(t) {
                Type::Or(a, b, _) if or => todo.extend([b, a]),
                Type::And(a, b) if !or => todo.extend([b, a]),
                _ => out.push(t),
            }
        }
        out
    }

    /// Determines whether `t` mentions a type variable.
    pub fn has_var(&self, t: TypeId) -> bool {
        self.any_mapped_part(t, &mut |u, x| u.var(x).is_some())
    }

    /// Calls `f` with each part of `t` and its variance, `t` being at variance `v` (dotty's
    /// `foldOver` of a `TypeAccumulator`): of a type argument `v` times that of its parameter,
    /// of a wildcard argument and a type's result `v`, of a lower bound and a parameter the
    /// opposite, of an alias, both ends of bounds `>: T <: T` (dotty: `T` once), a match type's
    /// scrutinee and a case's pattern 0, of a prefix never negative. The class of a `this` is left
    /// out. `f` walks on into the part by calling `fold_over`, and handles the kinds of types it
    /// has its own rules for before.
    pub fn fold_over(&mut self, t: TypeId, v: i8, f: &mut dyn FnMut(&mut Self, TypeId, i8)) {
        let signs = match *self.ty(t) {
            Type::Applied(tycon, args) => self.tycon_variances(tycon, self.types_of(args).len()),
            _ => Vec::new(),
        };
        self.fold_over_args(t, v, &signs, f);
    }

    /// Does what `fold_over` does, the arguments of an applied type `t` at the variances `signs`.
    pub fn fold_over_args(
        &mut self,
        t: TypeId,
        v: i8,
        signs: &[i8],
        f: &mut dyn FnMut(&mut Self, TypeId, i8),
    ) {
        if self.this_of(t).is_some() {
            return;
        }
        for i in 0.. {
            let Some((x, at)) = self.part(t, i) else { break };
            let inner = match at {
                At::Same => v,
                At::Arg(i) => self.arg_variance(x, signs.get(i).copied().unwrap_or(0), v),
                At::Negated => -v,
                At::Invariant => 0,
                At::Prefix => v.max(0),
            };
            f(self, x, inner);
        }
    }

    /// Determines the variance of argument `arg` of an applied type at variance `v` whose
    /// parameter has variance `pv`: `v` for a wildcard argument, else `v * pv`.
    pub fn arg_variance(&self, arg: TypeId, pv: i8, v: i8) -> i8 {
        match self.ty(arg) {
            Type::Bounds(..) | Type::Wildcard(_) => v,
            _ => v * pv,
        }
    }

    /// Determines the parts of `t` with their variances as `fold_over` passes them, for a walk
    /// that needs more than the `Universe` on each part.
    pub fn parts_at(&mut self, t: TypeId, v: i8) -> Vec<(TypeId, i8)> {
        let mut parts = Vec::new();
        self.fold_over(t, v, &mut |_, x, v| parts.push((x, v)));
        parts
    }

    /// Determines what `parts_at` does, the arguments of an applied type `t` at the variances
    /// `signs`.
    pub fn parts_at_args(&mut self, t: TypeId, v: i8, signs: &[i8]) -> Vec<(TypeId, i8)> {
        let mut parts = Vec::new();
        self.fold_over_args(t, v, signs, &mut |_, x, v| parts.push((x, v)));
        parts
    }
}
