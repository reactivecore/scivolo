// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/TreeInfo.scala
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//! How pure typed trees are, as the inliner and the macro host ask (dotty's `exprPurity`,
//! `refPurity` and `isPureApply`).

use super::Inlining;
use super::erased::is_pure_erased_value;
use crate::tpd::{TNodeId, Tpd, Tree as T};
use names::nme;
use rustc_hash::FxHashSet;
use tasty::tags::{CASE, INLINE, LAZY, MUTABLE, STABLE, SYNTHETIC, TRAIT};
use tasty::{Kind, SymbolId, Type, Universe};

pub const IMPURE: u8 = 0;
pub const IDEMPOTENT: u8 = 1;
pub const PURE: u8 = 3;
const PATH: u8 = 4;
pub const IDEMPOTENT_PATH: u8 = IDEMPOTENT | PATH;
pub const PURE_PATH: u8 = PURE | PATH;

/// Whether purity `p` has every property of `level`.
pub fn at_least(p: u8, level: u8) -> bool {
    p & level == level
}

/// The classes whose operations on constants dotty folds.
pub const PRIMITIVE_OWNERS: [&str; 9] = [
    "scala.Int",
    "scala.Long",
    "scala.Float",
    "scala.Double",
    "scala.Char",
    "scala.Short",
    "scala.Byte",
    "scala.Boolean",
    "java.lang.String",
];

/// The trees and symbols purity reads, `with_inits` the classes of the unit known to run code.
pub struct Purity<'a> {
    pub u: &'a mut Universe,
    pub tpd: &'a Tpd,
    pub with_inits: &'a FxHashSet<SymbolId>,
}

impl Inlining<'_> {
    pub fn pure(&mut self) -> Purity<'_> {
        Purity { u: self.u, tpd: self.tpd, with_inits: &self.with_inits }
    }
}

impl Purity<'_> {
    /// Determines how pure expression `t` is, from `IMPURE` to `PURE_PATH` (dotty's `exprPurity`):
    /// `this`, literals, `new` and lambdas are pure; references and selections as their symbols;
    /// calls pure when they fold to a constant or are a case class `apply` without initialization
    /// code, idempotent on stable members; blocks as their statements and result; else impure.
    pub fn purity(&mut self, t: TNodeId) -> u8 {
        match self.tpd.tree(t).clone() {
            T::This { .. } | T::Super { .. } | T::Literal { .. } | T::ClassLiteral { .. } => PURE_PATH,
            T::Ident { .. } => self.ref_purity(t),
            T::Select { qualifier, .. } => self.ref_purity(t) & self.purity(qualifier),
            T::New { .. } | T::Closure { .. } => PURE,
            T::TypeApply { fun, .. } => {
                let applied = self.tpd.get(t).tpe.is_none_or(|x| {
                    let w = self.u.widen(x);
                    !matches!(self.u.ty(w), Type::Method { .. } | Type::Poly { .. })
                });
                let callee = self.tpd.sym(fun).map(|s| self.u.full_name(s));
                match callee.as_deref() {
                    _ if !applied => self.purity(fun),
                    Some("scala.Any.$asInstanceOf$") => match *self.tpd.tree(fun) {
                        T::Select { qualifier, .. } => self.purity(qualifier) & PURE,
                        _ => IMPURE,
                    },
                    Some("scala.Predef.classOf") => PURE,
                    _ if is_pure_erased_value(self.u, self.tpd, t, fun) => PURE,
                    _ => IMPURE,
                }
            }
            T::Apply { fun, args } => {
                let args = self.tpd.items(args).to_vec();
                let all = args.into_iter().fold(self.purity(fun), |p, a| p & self.purity(a));
                let part = self.tpd.meth_part(fun);
                let named = matches!(self.tpd.tree(part), T::Ident { .. } | T::Select { .. });
                let callee = named.then(|| self.tpd.sym(part)).flatten();
                if self.is_pure_apply(t, callee) {
                    all & PURE
                } else if callee.is_some_and(|s| self.is_stable_member(s)) {
                    all & IDEMPOTENT
                } else {
                    IMPURE
                }
            }
            T::Typed { expr, .. } | T::NamedArg { arg: expr, .. } => self.purity(expr),
            T::Block { stats: defs, expr } | T::Inlined { bindings: defs, expansion: expr, .. } => {
                let defs = self.tpd.items(defs).to_vec();
                defs.into_iter().fold(self.purity(expr), |p, s| p & self.stat_purity(s))
            }
            _ => IMPURE,
        }
    }

    fn stat_purity(&mut self, s: TNodeId) -> u8 {
        match *self.tpd.tree(s) {
            T::DefDef { .. } | T::TypeDef { .. } | T::Import { .. } => PURE,
            T::ValDef { rhs, .. } => {
                let mutable = self.tpd.sym(s).is_some_and(|v| self.u.symbol(v).flags.has(MUTABLE));
                match rhs {
                    _ if mutable => IMPURE,
                    Some(r) => self.purity(r) & PURE,
                    None => PURE,
                }
            }
            _ => IMPURE,
        }
    }

    /// Determines the purity of reference `t` (dotty's `refPurity`): a pure path for a method
    /// with parameters, a constant or a stable value.
    pub fn ref_purity(&mut self, t: TNodeId) -> u8 {
        let Some(tpe) = self.tpd.get(t).tpe else { return IMPURE };
        let widened = self.u.widen(tpe);
        let monomorphic = self.u.strip_poly(widened);
        if matches!(self.u.ty(monomorphic), Type::Method { .. })
            || matches!(self.u.ty(tpe), Type::Constant(..) | Type::Str(_))
        {
            return PURE_PATH;
        }
        let Some(s) = self.tpd.sym(t) else { return IMPURE };
        if !self.is_stable_member(s) {
            return IMPURE;
        }
        if self.u.is_module(s) {
            let no_inits = self.u.module_class(s).is_some_and(|c| self.is_no_inits_class(c));
            return if no_inits { PURE_PATH } else { IDEMPOTENT_PATH };
        }
        if self.u.symbol(s).flags.has(LAZY) { IDEMPOTENT_PATH } else { PURE_PATH }
    }

    /// Whether term `s` denotes the same value each time (dotty's `isStableMember`).
    pub fn is_stable_member(&mut self, s: SymbolId) -> bool {
        let sym = self.u.symbol(s);
        match sym.kind {
            Kind::Param if sym.flags.has(INLINE) => false,
            Kind::Param | Kind::Val if sym.flags.has(MUTABLE) => false,
            Kind::Param | Kind::Val => {
                let info = self.u.info(s);
                self.u.by_name(info).is_none()
            }
            Kind::Def => sym.flags.has(STABLE),
            _ => true,
        }
    }

    /// Whether `t`, a call of `callee`, is a constant operation of a primitive class, a
    /// constructor call or a synthetic case class `apply` (dotty's `isPureApply`).
    pub fn is_pure_apply(&mut self, t: TNodeId, callee: Option<SymbolId>) -> bool {
        let Some(s) = callee else { return false };
        if self.u.symbol(s).name == nme::CONSTRUCTOR {
            return self.is_stable_member(s);
        }
        if self.is_pure_synthetic_case_apply(s) {
            return true;
        }
        let Some(tpe) = self.tpd.get(t).tpe else { return false };
        let constant = matches!(self.u.ty(tpe), Type::Constant(..) | Type::Str(_));
        constant && self.u.is_known_pure_op(s)
    }

    /// Whether `s` is the synthetic `apply` of the companion of a case class without
    /// initialization code (dotty's `isPureSyntheticCaseApply`).
    fn is_pure_synthetic_case_apply(&mut self, s: SymbolId) -> bool {
        let sym = self.u.symbol(s);
        if sym.kind != Kind::Def || !sym.flags.has(SYNTHETIC) || sym.name != nme::APPLY {
            return false;
        }
        let Some(owner) = sym.owner.filter(|&o| self.u.is_module_class(o)) else { return false };
        let cls = self.u.companion_class(owner).filter(|&c| self.u.symbol(c).flags.has(CASE));
        cls.is_some_and(|c| !self.u.symbol(c).flags.has(TRAIT) && self.is_no_inits_class(c))
    }

    pub fn is_pure_expr(&mut self, t: TNodeId) -> bool {
        at_least(self.purity(t), PURE)
    }

    pub fn is_idempotent_expr(&mut self, t: TNodeId) -> bool {
        at_least(self.purity(t), IDEMPOTENT)
    }

    /// Whether `t` is a pure path, or pure of a constant type (dotty's `isPurePath`).
    pub fn is_pure_path(&mut self, t: TNodeId) -> bool {
        let p = self.purity(t);
        if self.has_constant_type(t) { at_least(p, PURE) } else { p == PURE_PATH }
    }

    /// Whether `t` is an idempotent path, or idempotent of a constant type (dotty's
    /// `isIdempotentPath`).
    pub fn is_idempotent_path(&mut self, t: TNodeId) -> bool {
        let level = if self.has_constant_type(t) { IDEMPOTENT } else { IDEMPOTENT_PATH };
        at_least(self.purity(t), level)
    }

    fn has_constant_type(&self, t: TNodeId) -> bool {
        let tpe = self.tpd.get(t).tpe;
        tpe.is_some_and(|x| matches!(self.u.ty(x), Type::Constant(..) | Type::Str(_)))
    }
}
