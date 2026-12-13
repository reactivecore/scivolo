// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeApplications.scala
//! Type lambdas applied to wildcards (dotty's `appliedTo` with its `Reducer`).

use super::{Kind, Universe};
use crate::approx::{Approx, map_over};
use crate::{Binder, NameId, Type, TypeId};

impl Universe {
    /// Applies type lambda `tycon` to `args`, some of them wildcards, reduced as dotty's
    /// `appliedTo` does outside `AllowLambdaWildcardApply`: a parameter given a wildcard becomes
    /// that wildcard as an argument of a class, as `X` in `[X] =>> List[X]`, and its upper bound
    /// elsewhere, its lower bound at a negative variance, as `X` in `[X] =>> Cell[X] & X` or the
    /// scrutinee of `Tuple.Union[? <: T]`, `T match { … }`. `None` if `tycon` is not a lambda or
    /// the result applies a type constructor other than a class to a wildcard (dotty's
    /// `isUnreducibleWild`).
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
        let reduced = Reducer { binder, names, args }.reduce(self, result, 1);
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
    fn arg(&self, u: &mut Universe, t: TypeId, v: i8) -> TypeId {
        match self.index(u, t).map(|i| self.args[i]) {
            Some(a) if matches!(u.ty(a), Type::Bounds(..)) => a,
            _ => self.reduce(u, t, v),
        }
    }

    /// `t` with the parameters replaced at variance `v` (dotty's `Reducer.apply`).
    fn reduce(&self, u: &mut Universe, t: TypeId, v: i8) -> TypeId {
        if let Some(i) = self.index(u, t) {
            let arg = self.args[i];
            return match *u.ty(arg) {
                Type::Bounds(lo, _) if v < 0 => lo,
                Type::Bounds(_, hi) => hi,
                _ => arg,
            };
        }
        if !u.any_part(t, &mut |u, x| self.index(u, x).is_some()) {
            return t;
        }
        let ty = *u.ty(t);
        match ty {
            Type::Applied(tycon, args)
                if u.referenced(tycon).is_some_and(|s| u.symbol(s).kind == Kind::Class) =>
            {
                let args = u.types_of(args).to_vec();
                let args: Vec<_> = args.into_iter().map(|a| self.arg(u, a, v)).collect();
                let tycon = self.reduce(u, tycon, v);
                u.intern_applied(tycon, &args)
            }
            Type::Refined(parent, name, info) if let Some(alias) = u.type_alias(info) => {
                let parent = self.reduce(u, parent, v);
                let info = match self.arg(u, alias, v) {
                    a if matches!(u.ty(a), Type::Bounds(..)) => a,
                    a => u.intern_type(Type::Alias(a)),
                };
                u.intern_type(Type::Refined(parent, name, info))
            }
            _ => map_over(u, t, v, &mut |u, x, v| Approx::Exact(self.reduce(u, x, v))).hi(),
        }
    }
}
