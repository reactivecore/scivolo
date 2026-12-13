// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeApplications.scala
//! Type lambdas applied to wildcards (dotty's `appliedTo` with its `Reducer`).

use super::{Kind, Universe};
use crate::{Binder, NameId, Type, TypeId};

impl Universe {
    /// Tells whether type lambda `lambda` reduces when applied to wildcards: each of its
    /// parameters occurs in its body only as an argument of an applied type, as `X` in
    /// `[X] =>> List[X]` (dotty's `Reducer` with `allReplaced`).
    pub fn reduces_with_wildcards(&self, lambda: TypeId) -> bool {
        let Some(l) = self.lambda(lambda) else { return false };
        let (binder, result, names) = (l.binder, l.result, l.names());
        let is_param = |u: &Universe, t: TypeId| match *u.ty(t) {
            Type::Param(b, _) => b == binder,
            Type::Local(b, n) => b.0 == binder.0 && names.contains(&n),
            _ => false,
        };
        let mut total = 0;
        self.for_each_part(result, &mut |u, x| total += usize::from(is_param(u, x)));
        as_args(self, result, &is_param) == Some(total)
    }

    /// Applies type lambda `tycon` to `args`, some of them wildcards, reduced as dotty's
    /// `appliedTo` does outside `AllowLambdaWildcardApply`: a parameter given a wildcard becomes
    /// that wildcard as an argument of a class, as `X` in `[X] =>> List[X]`, and its upper bound
    /// elsewhere, its lower bound at a negative variance, as `X` in `[X] =>> Cell[X] & X` or the
    /// scrutinee of `Tuple.Union[? <: T]`, `T match { … }`. `None` if `tycon` is not a lambda, a
    /// parameter occurs in a type other than an application, intersection, union, annotation,
    /// refinement, bounds or match type, or the result applies
    /// a type constructor other than a class to a wildcard (dotty's `isUnreducibleWild`).
    pub fn wildcard_applied(&mut self, tycon: TypeId, args: &[TypeId]) -> Option<TypeId> {
        let l = self.lambda(tycon)?;
        let (binder, result, names) = (l.binder, l.result, l.names());
        if names.len() != args.len() {
            return None;
        }
        let inner = self.applied(result).map(|(inner, _)| inner);
        let result = match inner.is_some_and(|i| self.referenced_alias(i).is_some()) {
            true => self.dealias(result),
            false => result,
        };
        let reducer = Reducer { binder, names, args };
        let reduced = reducer.reduce(self, result, 1)?;
        (!self.is_unreducible_wild(reduced)).then_some(reduced)
    }
}

/// The parameters of a type lambda and the arguments, some of them wildcards, it is applied to
/// (dotty's `Reducer`).
struct Reducer<'a> {
    binder: Binder,
    names: Vec<NameId>,
    args: &'a [TypeId],
}

impl Reducer<'_> {
    /// The index of the parameter `t` refers to, if it is one.
    fn index(&self, u: &Universe, t: TypeId) -> Option<usize> {
        match *u.ty(t) {
            Type::Param(b, i) if b == self.binder => Some(i as usize),
            Type::Local(b, n) if b.0 == self.binder.0 => self.names.iter().position(|&m| m == n),
            _ => None,
        }
    }

    /// Argument `t` of a class: the wildcard if it is a parameter given one, else reduced at
    /// variance `v` (dotty's `applyArg`).
    fn arg(&self, u: &mut Universe, t: TypeId, v: i8) -> Option<TypeId> {
        match self.index(u, t).map(|i| self.args[i]) {
            Some(a) if matches!(u.ty(a), Type::Bounds(..)) => Some(a),
            _ => self.reduce(u, t, v),
        }
    }

    /// `t` with the parameters replaced at variance `v` (dotty's `Reducer.apply`); `None` for a
    /// parameter in a type the port does not cover.
    fn reduce(&self, u: &mut Universe, t: TypeId, v: i8) -> Option<TypeId> {
        if let Some(i) = self.index(u, t) {
            let arg = self.args[i];
            return Some(match *u.ty(arg) {
                Type::Bounds(lo, _) if v < 0 => lo,
                Type::Bounds(_, hi) => hi,
                _ => arg,
            });
        }
        if !u.any_part(t, &mut |u, x| self.index(u, x).is_some()) {
            return Some(t);
        }
        let reduced = match *u.ty(t) {
            Type::Applied(tycon, args) => {
                let args = u.types_of(args).to_vec();
                let class = u.referenced(tycon).is_some_and(|s| u.symbol(s).kind == Kind::Class);
                let variances = u.tycon_variances(tycon, args.len());
                let tycon = self.reduce(u, tycon, v)?;
                let mut reduced = Vec::with_capacity(args.len());
                for (&a, &av) in args.iter().zip(&variances) {
                    let av = u.arg_variance(a, av, v);
                    reduced.push(if class { self.arg(u, a, v)? } else { self.reduce(u, a, av)? });
                }
                return Some(u.intern_applied(tycon, &reduced));
            }
            Type::And(a, b) => Type::And(self.reduce(u, a, v)?, self.reduce(u, b, v)?),
            Type::Or(a, b, soft) => Type::Or(self.reduce(u, a, v)?, self.reduce(u, b, v)?, soft),
            Type::Annotated(a, _) => {
                let parent = self.reduce(u, a, v)?;
                return Some(u.derived_annotated(t, parent));
            }
            Type::Bounds(lo, hi) => Type::Bounds(self.reduce(u, lo, -v)?, self.reduce(u, hi, v)?),
            Type::Match { bound, scrutinee, cases } => {
                let cases = u.types_of(cases).to_vec();
                let cases = cases.into_iter().map(|c| self.reduce(u, c, v)).collect::<Option<Vec<_>>>()?;
                let cases = u.intern_types(&cases);
                Type::Match {
                    bound: self.reduce(u, bound, v)?,
                    scrutinee: self.reduce(u, scrutinee, 0)?,
                    cases,
                }
            }
            Type::Refined(parent, name, info) => {
                let parent = self.reduce(u, parent, v)?;
                let info = match u.type_alias(info) {
                    Some(alias) => match self.arg(u, alias, v)? {
                        a if matches!(u.ty(a), Type::Bounds(..)) => a,
                        a => u.intern_type(Type::Alias(a)),
                    },
                    None => self.reduce(u, info, v)?,
                };
                Type::Refined(parent, name, info)
            }
            _ => return None,
        };
        Some(u.intern_type(reduced))
    }
}

/// How many of the parts `is_param` accepts occur in `t` as arguments of applied types, through
/// applications, intersections, unions and annotations; `None` if one occurs elsewhere first.
fn as_args(u: &Universe, t: TypeId, is_param: &dyn Fn(&Universe, TypeId) -> bool) -> Option<usize> {
    if is_param(u, t) {
        return None;
    }
    match *u.ty(t) {
        Type::Applied(tycon, args) => {
            let mut n = as_args(u, tycon, is_param)?;
            for &a in u.types_of(args) {
                n += if is_param(u, a) { 1 } else { as_args(u, a, is_param)? };
            }
            Some(n)
        }
        Type::And(a, b) | Type::Or(a, b, _) => Some(as_args(u, a, is_param)? + as_args(u, b, is_param)?),
        Type::Annotated(a, _) => as_args(u, a, is_param),
        Type::Refined(parent, _, info) => {
            let n = as_args(u, parent, is_param)?;
            Some(n + usize::from(u.type_alias(info).is_some_and(|a| is_param(u, a))))
        }
        _ => Some(0),
    }
}
