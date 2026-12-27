// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//! The checks of one type constructor applied to arguments (dotty's `checkAppliedType`).

use super::inferred_type_checks::rec_of_this;
use super::{Typer, errors};
use syntax::ast::Span;
use tasty::{Kind, SymbolId, Type, TypeId, Universe};

/// The full name of the module of the compile-time operations on `Int`.
const COMPILETIME_INT: &str = "scala.compiletime.ops.int$";

/// A type constructor applied to arguments, from a tree or a part of an inferred type.
pub struct Application<'a> {
    /// The applied type.
    pub tpe: TypeId,
    pub tycon: TypeId,
    pub args: &'a [TypeId],
    /// Where each argument's error is reported.
    pub arg_spans: &'a [Span],
    /// Where an error of the application as a whole is reported.
    pub span: Span,
    /// The recursive types around `tpe`: an argument that is the `this` of one conforms to an
    /// upper bound if that type does (dotty's `RecThis.underlying`).
    pub recs: &'a [TypeId],
}

impl Typer<'_> {
    /// Reports `app` if it applies an abstract higher-kinded type to a wildcard (E043) or an
    /// argument is outside its bounds (E057), each error naming the inferred type `inferred` it is
    /// a part of, if any. Inside a case this typer did not type if `untyped`: then arguments or
    /// bounds with abstract types are not checked (dotty's `checkAppliedType`).
    pub fn check_application(&mut self, app: &Application, untyped: bool, inferred: Option<TypeId>) {
        let &Application { tpe, tycon, args: arg_types, arg_spans, span, recs } = app;
        if matches!(self.u.ty(tpe), Type::Error | Type::And(..) | Type::Or(..))
            || arg_types.iter().any(|&a| matches!(self.u.ty(a), Type::Error | Type::ByName(_)))
        {
            return;
        }
        if self.is_unreducible_wild(tycon, arg_types) {
            let opaque =
                self.u.sym_of(tycon).is_some_and(|s| self.u.symbol(s).flags.has(tasty::tags::OPAQUE));
            let lambda = Some(self.u.dealias(tycon)).filter(|&d| !opaque && self.u.lambda(d).is_some());
            let mut msg = errors::unreducible_application(&self.u.show_user(lambda.unwrap_or(tycon)));
            msg.text.push_str(&self.place_in_inferred(tpe, inferred));
            self.error_at(span, msg);
            return;
        }
        let Some(bounds) = self.param_bounds(tpe, tycon, arg_types) else { return };
        if arg_types.iter().any(|&a| self.u.bounds(a).is_some()) && self.is_wildcard_f_bound(tpe, arg_types) {
            return;
        }
        for ((&at, &arg), bounds) in arg_spans.iter().zip(arg_types).zip(bounds) {
            let Some((lo, hi)) = self.u.bounds(bounds) else { continue };
            if untyped && (self.has_abstract_part(arg) || self.has_abstract_part(bounds)) {
                continue;
            }
            let pure_free = self.without_pure(hi);
            let (arg_lo, arg_hi) = self.u.bounds(arg).unwrap_or((arg, arg));
            let outer = self.u.set_checks_bounds_or_self_type(true);
            let below = rec_of_this(self.u, recs, arg_lo).unwrap_or(arg_lo);
            let upper = self.is_nothing_arg(arg_lo)
                || pure_free.is_none_or(|hi| self.types().frozen_conforms(below, hi));
            let hi = pure_free.unwrap_or(hi);
            let lower = self.types().frozen_conforms(lo, arg_hi);
            self.u.set_checks_bounds_or_self_type(outer);
            if upper && lower {
                continue;
            }

            let shown = self.u.show_user(arg);
            let violated = [(!upper).then_some(("upper", hi)), (!lower).then_some(("lower", lo))];
            let message = match arg_lo != arg_hi {
                true => errors::does_not_overlap_bound,
                false => errors::does_not_conform_to_bound,
            };
            for (which, bound) in violated.into_iter().flatten() {
                let mut msg = message(&shown, which, &self.u.show_user(bound));
                msg.text.push_str(&self.place_in_inferred(tpe, inferred));
                self.error_at(at, msg);
            }
        }
    }

    /// Whether `tycon` applied to `args` is an abstract higher-kinded type applied to a wildcard
    /// (dotty's `isUnreducibleWild`), opaque types as `O[?]` included; `scala.compiletime.ops.int.S`
    /// of one argument is left out. A type lambda or an alias of one, not of a match type, counts
    /// unless each parameter given a wildcard stands once as an argument of a class at the top of
    /// its result, as `X` in `[X] =>> Map[X, Int]` and not in `[X] =>> List[List[X]]` (dotty's
    /// `Reducer` under `AllowLambdaWildcardApply`).
    pub fn is_unreducible_wild(&mut self, tycon: TypeId, args: &[TypeId]) -> bool {
        if !args.iter().any(|&a| self.u.bounds(a).is_some()) {
            return false;
        }
        let Some((_, s)) = self.tycon_symbol(tycon) else {
            return self.u.lambda(tycon).is_some() && !reduces_strictly(self.u, tycon, args);
        };
        if !matches!(self.u.symbol(s).kind, Kind::Type | Kind::TypeParam)
            || args.len() == 1 && self.is_compiletime_succ(s)
        {
            return false;
        }
        if self.u.symbol(s).flags.has(tasty::tags::OPAQUE) {
            return true;
        }
        self.complete(s);
        let lambda = self.u.dealias(tycon);
        if lambda != tycon
            && let Some(result) = self.u.lambda(lambda).map(|l| l.result)
        {
            return !matches!(self.u.ty(result), Type::Match { .. })
                && !reduces_strictly(self.u, lambda, args);
        }
        let info = self.u.info(s);
        match self.u.lambda(info).map(|l| l.result) {
            Some(result) => self.u.bounds(result).is_some(),
            None => self.u.bounds(info).is_some_and(|(_, hi)| self.u.lambda(hi).is_some()),
        }
    }

    /// Whether `s` is `scala.compiletime.ops.int.S`.
    fn is_compiletime_succ(&mut self, s: SymbolId) -> bool {
        let Some(owner) = self.u.symbol(s).owner else { return false };
        self.u.symbol(s).name == "S" && self.u.full_name(owner) == COMPILETIME_INT
    }

    /// Whether `t` refers to a type parameter or an abstract type member.
    fn has_abstract_part(&mut self, t: TypeId) -> bool {
        self.u.any_part_mut(t, &mut |u, part| {
            let Some(s) = u.sym_of(part) else { return false };
            match u.symbol(s).kind {
                Kind::TypeParam => true,
                Kind::Type => u.alias_of(s).is_none(),
                _ => false,
            }
        })
    }
}

/// Tells whether type lambda `lambda` applied to `args` reduces with each wildcard argument
/// replacing its parameter where that stands once as an argument of a class application at the
/// top of the lambda's result, an applied alias there other than one of a match type replaced by its
/// right-hand side, as `Opt[X]` of `type Opt[X] = Option[X]` (dotty's `Reducer` under
/// `AllowLambdaWildcardApply`).
fn reduces_strictly(u: &mut Universe, lambda: TypeId, args: &[TypeId]) -> bool {
    let Some(l) = u.lambda(lambda) else { return true };
    let (binder, names, result) = (l.binder, l.names(), l.result);
    let result = match u.dealias(result) {
        d if u.applied(result).is_some() && !matches!(u.ty(d), Type::Match { .. }) => d,
        _ => result,
    };
    let wild: Vec<bool> = args.iter().map(|&a| u.bounds(a).is_some()).collect();
    let param = move |u: &Universe, t: TypeId| match *u.ty(t) {
        Type::Param(b, i) if b == binder => Some(i as usize),
        Type::Local(b, n) if b.0 == binder.0 => names.iter().position(|&m| m == n),
        _ => None,
    };
    let mut reducer = StrictReducer { wild: &wild, available: wild.clone(), param: &param };
    reducer.reduces(u, result)
}

/// The walk of [`reduces_strictly`]: the parameters with a wildcard argument, those that may still
/// be replaced at the current level, and how a type is recognized as a parameter.
struct StrictReducer<'a> {
    wild: &'a [bool],
    available: Vec<bool>,
    param: &'a dyn Fn(&Universe, TypeId) -> Option<usize>,
}

impl StrictReducer<'_> {
    /// Tells whether `t` reduces at the current level.
    fn reduces(&mut self, u: &mut Universe, t: TypeId) -> bool {
        if let Some(i) = (self.param)(u, t) {
            return !self.wild.get(i).copied().unwrap_or(false);
        }
        let ty = *u.ty(t);
        let alias = |u: &Universe, info| u.type_alias(info);
        match ty {
            Type::Applied(c, list) if is_class_tycon(u, c) => {
                let args = u.types_of(list).to_vec();
                self.reduces(u, c) && args.into_iter().all(|a| self.reduces_arg(u, a))
            }
            Type::Refined(parent, _, info) if let Some(alias) = alias(u, info) => {
                self.reduces(u, parent) && self.reduces_arg(u, alias)
            }
            Type::Applied(..) | Type::Bounds(..) => {
                self.nested(u, |r, u| u.parts(t).collect::<Vec<_>>().into_iter().all(|c| r.reduces(u, c)))
            }
            _ => u.parts(t).collect::<Vec<_>>().into_iter().all(|c| self.reduces(u, c)),
        }
    }

    /// Tells whether argument `a` of a class application reduces: a parameter with a wildcard
    /// still available is replaced, anything else reduces at a nested level.
    fn reduces_arg(&mut self, u: &mut Universe, a: TypeId) -> bool {
        if let Some(i) = (self.param)(u, a)
            && self.available.get(i).copied().unwrap_or(false)
        {
            self.available[i] = false;
            return true;
        }
        self.nested(u, |r, u| r.reduces(u, a))
    }

    /// Runs `op` with no parameter available for replacement.
    fn nested(&mut self, u: &mut Universe, op: impl FnOnce(&mut Self, &mut Universe) -> bool) -> bool {
        let saved = std::mem::replace(&mut self.available, vec![false; self.wild.len()]);
        let reduces = op(self, u);
        self.available = saved;
        reduces
    }
}

/// Tells whether type constructor `c` is a class or an alias of a class or of a lambda applying
/// a class, as `List` for `scala.collection.immutable.List`.
fn is_class_tycon(u: &mut Universe, c: TypeId) -> bool {
    let is_class = |u: &mut Universe, t: TypeId| {
        let s = match *u.ty(t) {
            Type::TypeRef(..) => u.resolve_ref(t),
            _ => u.sym_of(t),
        };
        s.is_some_and(|s| u.is_class(s))
    };
    if is_class(u, c) {
        return true;
    }
    let d = u.dealias(c);
    let result = u.lambda(d).map(|l| l.result);
    let body = result.and_then(|r| u.applied(r).map(|(t, _)| t));
    d != c && (is_class(u, d) || body.is_some_and(|t| is_class(u, t)))
}
