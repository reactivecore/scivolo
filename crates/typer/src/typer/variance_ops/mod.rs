// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//   compiler/src/dotty/tools/dotc/typer/VarianceChecker.scala
//! The type parameter occurring in a type where its variance does not allow it (dotty's
//! `VarianceChecker.Validator` and `checkLambda`, over `TypeAccumulator.foldOver`).

mod constructors;
mod relative;

use super::Typer;
use crate::sealed::is_contained_in;
use crate::symbols::Syms;
use rustc_hash::FxHashMap;
use tasty::tags::{CONTRAVARIANT as CONTRA_TAG, COVARIANT as CO_TAG};
use tasty::{Binder, SymbolId, Type, TypeId, Universe};

pub const INVARIANT: u8 = 0;
pub const COVARIANT: u8 = 1;
pub const CONTRAVARIANT: u8 = 2;
pub const BIVARIANT: u8 = 3;

/// How deep `misplaced` goes into a type and the aliases it refers to.
const MAX_DEPTH: u32 = 256;

/// Swaps covariant and contravariant, as a method parameter's position does.
pub fn flip(v: u8) -> u8 {
    (v & COVARIANT) << 1 | (v & CONTRAVARIANT) >> 1
}

/// Names variance `v` as dotty's messages do.
pub fn label(v: u8) -> &'static str {
    match v {
        COVARIANT => "covariant",
        CONTRAVARIANT => "contravariant",
        BIVARIANT => "bivariant",
        _ => "invariant",
    }
}

/// The variance type parameter `s` is declared with.
pub fn declared(u: &Universe, s: SymbolId) -> u8 {
    let flags = u.symbol(s).flags;
    u8::from(flags.has(CO_TAG)) | (u8::from(flags.has(CONTRA_TAG)) << 1)
}

/// Whether annotation class type `annot` is `@uncheckedVariance`.
pub fn is_unchecked_variance(u: &mut Universe, annot: TypeId) -> bool {
    u.is_class_named(annot, crate::defn::UNCHECKED_VARIANCE)
}

/// Converts the variance sign `v` (+1, -1, 0) to a variance.
pub fn of_sign(v: i8) -> u8 {
    match v {
        1 => COVARIANT,
        -1 => CONTRAVARIANT,
        _ => INVARIANT,
    }
}

/// What is checked: the type parameters of enclosing classes in the type of a definition, or the
/// parameters of a type lambda with their declared variances.
#[derive(Clone, Copy)]
pub enum Checked<'a> {
    Definition(SymbolId),
    Lambda(Binder, &'a [i8]),
}

/// A type parameter where its variance does not allow it and the variance required there: an
/// enclosing class's, or a lambda's by index; or a check that does not end.
pub enum Misplaced {
    Class(SymbolId, u8),
    Lambda(usize, u8),
    /// An alias reached again inside its own expansion, as `A.T` in
    /// `object A { type T = (B.T, Int) }; object B { type T = Option[A.T] }`.
    Cyclic,
    /// A type nested deeper than `MAX_DEPTH`.
    TooDeep,
}

/// Finds the type parameters that occur in a type where their declared variance does not allow
/// it, as `A` in `class C[+A] { def f(a: A): Unit }`, and infers the variances of the parameters
/// of type aliases such as `type F[X] = X => Int` from where they occur.
pub struct VarianceOps<'a> {
    /// The universe the checked types live in.
    pub u: &'a mut Universe,
    /// The script symbols, for their dotty flags.
    pub syms: &'a Syms,
    /// The variances of the parameters of each alias's type lambda, once asked for; all +1 while
    /// they are computed.
    pub aliases: &'a mut FxHashMap<Binder, Vec<i8>>,
    /// The aliases whose expansions `misplaced` is checking.
    pub followed: Vec<SymbolId>,
}

impl Typer<'_> {
    /// Starts variance queries over the universe and the variances of aliases inferred so far.
    pub fn variance_ops(&mut self) -> VarianceOps<'_> {
        VarianceOps { u: self.u, syms: &self.syms, aliases: &mut self.alias_variances, followed: Vec::new() }
    }
}

impl VarianceOps<'_> {
    /// Finds the first type parameter that `checked` restricts occurring in `t` at variance `v`
    /// (+1, -1 or 0) where its own does not allow it (dotty's `Validator.apply`, `checkLambda`'s
    /// `checkOK`): `A` in the parameter type of `def f(a: A)` in `class C[+A]`. Parts annotated
    /// `@uncheckedVariance` are skipped. An alias reached inside its own expansion, where dotty's
    /// check recurses without end, gives `Cyclic`; a type deeper than `MAX_DEPTH`, `TooDeep`.
    pub fn misplaced(&mut self, checked: Checked, t: TypeId, v: i8, depth: u32) -> Option<Misplaced> {
        if depth > MAX_DEPTH {
            return Some(Misplaced::TooDeep);
        }
        let go = |s: &mut Self, t, v| s.misplaced(checked, t, v, depth + 1);
        match (*self.u.ty(t), checked) {
            (Type::Param(b, i), Checked::Lambda(binder, variances)) if b == binder => {
                let own = variances.get(i as usize).copied().unwrap_or(0);
                (own != 0 && own != v).then_some(Misplaced::Lambda(i as usize, of_sign(v)))
            }
            (Type::Sym(p, _), Checked::Lambda(..)) => p.and_then(|p| go(self, p, v.max(0))),
            (Type::Sym(p, _), Checked::Definition(base)) => self.misplaced_ref(base, t, p, v, depth),
            (Type::TypeRef(p, _), Checked::Definition(base)) => {
                self.misplaced_ref(base, t, Some(p), v, depth)
            }
            (Type::TypeRef(p, _) | Type::TermRef(p, _), _) => go(self, p, v.max(0)),
            (Type::Applied(tycon, args), _) => {
                let variances = match (self.u.param_ref(tycon), checked) {
                    (Some((b, i)), Checked::Definition(base)) => self.poly_param_variances(base, b, i),
                    _ => self.tycon_variances(tycon),
                };
                go(self, tycon, v).or_else(|| {
                    (0..self.u.types_of(args).len()).find_map(|i| {
                        let a = self.u.types_of(args)[i];
                        let av = match *self.u.ty(a) {
                            Type::Bounds(..) | Type::Wildcard(_) => v,
                            _ => v * variances.get(i).copied().unwrap_or(0),
                        };
                        go(self, a, av)
                    })
                })
            }
            (Type::Annotated(_, annot), _) if is_unchecked_variance(self.u, annot) => None,
            (Type::Annotated(inner, _), _) => go(self, inner, v),
            (Type::Bounds(lo, hi), _) if lo == hi => go(self, lo, 0),
            (Type::Bounds(lo, hi), _) => go(self, lo, -v).or_else(|| go(self, hi, v)),
            (Type::Alias(a), _) => go(self, a, 0),
            (Type::And(a, b) | Type::Or(a, b, _) | Type::Super(a, b), _) => {
                go(self, a, v).or_else(|| go(self, b, v))
            }
            (Type::Refined(p, _, info), _) => go(self, p, v).or_else(|| go(self, info, v)),
            (Type::Method { params, result, .. } | Type::Poly { params, result, .. }, _) => {
                let params = self.u.params_of(params).to_vec();
                params.into_iter().find_map(|(_, p)| go(self, p, -v)).or_else(|| go(self, result, v))
            }
            (Type::Lambda { params, result, .. }, _) => {
                let pv = if matches!(self.u.ty(result), Type::MatchCase(..)) { 0 } else { -v };
                let params = self.u.params_of(params).to_vec();
                params.into_iter().find_map(|(_, p)| go(self, p, pv)).or_else(|| go(self, result, v))
            }
            (Type::Match { bound, scrutinee, cases }, _) => go(self, bound, v)
                .or_else(|| go(self, scrutinee, 0))
                .or_else(|| self.u.types_of(cases).to_vec().into_iter().find_map(|c| go(self, c, v))),
            (Type::MatchCase(pat, body), _) => go(self, pat, 0).or_else(|| go(self, body, v)),
            (
                Type::Flexible(x)
                | Type::ByName(x)
                | Type::Rec(_, x)
                | Type::Skolem(_, x)
                | Type::Wildcard(Some(x)),
                _,
            ) => go(self, x, v),
            _ => None,
        }
    }

    /// `misplaced` for reference `t` with prefix `prefix` in the type of definition `base`.
    fn misplaced_ref(
        &mut self,
        base: SymbolId,
        t: TypeId,
        prefix: Option<TypeId>,
        v: i8,
        depth: u32,
    ) -> Option<Misplaced> {
        let checked = Checked::Definition(base);
        if let Some(s) = self.u.referenced(t) {
            let owner = self.u.symbol(s).owner;
            if declared(self.u, s) != INVARIANT && owner.is_some_and(|o| is_contained_in(self.u, base, o)) {
                return self.misplaced_symbol(s, base, v);
            }
            if let Some(alias) = self.u.alias_of(s)
                && !self.u.is_match(alias)
            {
                if self.followed.contains(&s) {
                    return Some(Misplaced::Cyclic);
                }
                self.followed.push(s);
                let found = self.misplaced(checked, alias, v, depth + 1);
                self.followed.pop();
                return found;
            }
        }
        prefix.and_then(|p| self.misplaced(checked, p, v.max(0), depth + 1))
    }
}
