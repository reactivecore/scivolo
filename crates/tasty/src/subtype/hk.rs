// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeApplications.scala
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Higher-kinded types: a type variable applied to arguments, constrained to a constructor of
//! the other side (dotty's `compareAppliedTypeParamRef`), and tuple classes as nested pairs.

use super::Cmp;
use crate::types::{Binder, NameId, Type, TypeId, VarId};
use crate::{ANY, FileId, Kind, NOTHING, SymbolId};
use names::tpnme;

/// The file of the binders of adapted constructors, numbered by the constructor they apply.
const ADAPTED: u32 = u32::MAX - 3;

impl Cmp<'_> {
    /// `a <: v[args]` for variable constructor `v` without instance: `v` above the constructor
    /// of `a`, or of a base type of `a`, applied to the arguments `args` leave over.
    pub fn var_constructor_above(&mut self, a: TypeId, var: TypeId, args: &[TypeId]) -> bool {
        let Some(v) = self.u.var(var).filter(|&v| self.can_constrain(v)) else { return false };
        let widened = self.u.widen(a);
        if self.below_known_constructor(v, args, widened) || self.unify_constructor(var, args, widened, true)
        {
            return true;
        }
        let Some(class) = self.u.class_symbol(widened) else { return false };
        let class_bounds = self.class_symbols(self.vars.declared_hi(v));
        for base in self.u.linearization(class) {
            if (class_bounds.is_empty() || class_bounds.iter().any(|&c| self.u.derives_from(base, c)))
                && let Some(base_type) = self.u.base_type(widened, base)
                && self.unify_constructor(var, args, base_type, true)
            {
                return true;
            }
        }
        false
    }

    /// Tells whether `a`, which contains type variables, is below the lower bound of constructor
    /// `v` applied to `args`, without constraining: `Int => (Int, ?A)` below `?F[?A]` for
    /// `?F >: [X] =>> Int => (Int, X)`, as the application of an instantiated variable is reduced
    /// before it is compared; dotty compares it unreduced, by its constructor.
    fn below_known_constructor(&mut self, v: VarId, args: &[TypeId], a: TypeId) -> bool {
        let (lo, _) = self.vars.bounds(v);
        if self.u.lambda(lo).is_none() {
            return false;
        }
        self.u.has_var(a) && {
            let applied = self.apply(lo, args);
            self.recur_fresh_frozen(a, applied)
        }
    }

    /// `v[args] <: b` for variable constructor `v` without instance: `v` below the constructor
    /// of `b`.
    pub fn var_constructor_below(&mut self, var: TypeId, args: &[TypeId], b: TypeId) -> bool {
        self.u.var(var).is_some_and(|v| self.can_constrain(v)) && self.unify_constructor(var, args, b, false)
    }

    /// Whether variable `var` can take the constructor of application `other`, its leading
    /// arguments fixed, so that `var[args]` is below `other` (above it if `from_below`); the
    /// constraint as before if not.
    fn unify_constructor(&mut self, var: TypeId, args: &[TypeId], other: TypeId, from_below: bool) -> bool {
        let Some((tycon, other_args)) = self.u.applied(other) else { return false };
        let other_args = other_args.to_vec();
        let Some(fixed) = other_args.len().checked_sub(args.len()) else { return false };
        if tycon == var {
            return false;
        }
        let v = self.u.var(var);
        let adapted = match fixed {
            0 => tycon,
            _ => {
                let binder = Binder(FileId(ADAPTED), tycon.0);
                let mut body_args = other_args[..fixed].to_vec();
                body_args.extend((0..args.len() as u32).map(|i| self.u.intern_type(Type::Param(binder, i))));
                let params = self.remaining_params(tycon, fixed, &body_args);
                let result = self.u.intern_applied(tycon, &body_args);
                self.u.intern_lambda(binder, &params, result)
            }
        };
        let mark = self.vars.mark();
        let constructor = v.is_none_or(|v| self.has_variances_of(v, adapted))
            && match from_below {
                _ if self.assumes_params => true,
                true => self.recur_fresh(adapted, var),
                false => self.recur_fresh(var, adapted),
            };
        let applied = self.apply(adapted, args);
        let unified = constructor
            && match from_below {
                true => self.recur(other, applied),
                false => self.recur(applied, other),
            };
        if !unified {
            self.vars.rollback(mark);
        }
        unified
    }

    /// Tells whether the parameters of constructor `tycon` have the variances type constructor variable
    /// `v` declares, as those of `Map` do not for an `F[+_, +_]` (dotty's `variancesConform` in
    /// `compareAppliedTypeParamRef`).
    fn has_variances_of(&mut self, v: VarId, tycon: TypeId) -> bool {
        let hi = self.vars.declared_hi(v);
        let Some(binder) = self.u.lambda(hi).map(|l| l.binder) else { return true };
        let tycon = self.eta_expand(tycon).unwrap_or(tycon);
        self.variances_conform(tycon, hi, binder)
    }

    /// The type parameters of constructor `tycon` after its first `fixed`, their bounds with its
    /// parameters replaced by `body_args`; named `X0`, … without bounds if `tycon` has none.
    fn remaining_params(
        &mut self,
        tycon: TypeId,
        fixed: usize,
        body_args: &[TypeId],
    ) -> Vec<(NameId, TypeId)> {
        let lambda = match *self.u.ty(tycon) {
            Type::Lambda { .. } => Some(tycon),
            _ => self.eta_expand(tycon).or_else(|| self.u.referenced_alias(tycon)),
        };
        let Some((binder, params)) = lambda
            .and_then(|l| self.u.lambda(l))
            .filter(|l| l.params.len() == body_args.len())
            .map(|l| (l.binder, l.params.to_vec()))
        else {
            let bounds = self.u.intern_type(Type::Bounds(NOTHING, ANY));
            return (0..body_args.len() - fixed)
                .map(|i| (self.u.intern_name(&format!("X{i}")), bounds))
                .collect();
        };
        let names: Vec<_> = params.iter().map(|&(n, _)| n).collect();
        let remaining = params.into_iter().skip(fixed);
        remaining.map(|(n, b)| (n, self.u.subst(b, binder, &names, body_args))).collect()
    }

    /// `(A, B, …)` for tuple class `c` applied to `args` as `A *: B *: … *: EmptyTuple.type`
    /// (dotty's `toNestedPairs`).
    pub fn nested_pairs(&mut self, c: SymbolId, args: &[TypeId]) -> Option<TypeId> {
        if !self.u.symbol(c).name.starts_with(tpnme::TUPLE) {
            return None;
        }
        let full = self.u.full_name(c);
        let arity: usize = full.strip_prefix("scala.Tuple")?.parse().ok()?;
        if arity != args.len() {
            return None;
        }
        let scala = self.u.package("scala")?;
        let found = |s: &mut Self, name: &str, kind: Kind| {
            let decl = s.u.decl(scala, name).ok()?;
            decl.into_iter().find(|&d| s.u.symbol(d).kind == kind)
        };
        let (pair, empty) = (found(self, "*:", Kind::Class)?, found(self, tpnme::EMPTY_TUPLE, Kind::Val)?);
        let (pair, mut t) =
            (self.u.intern_type(Type::Sym(None, pair)), self.u.intern_type(Type::Sym(None, empty)));
        for &arg in args.iter().rev() {
            t = self.u.intern_applied(pair, &[arg, t]);
        }
        Some(t)
    }
}
