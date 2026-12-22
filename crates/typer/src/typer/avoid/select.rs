// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Selections on an approximated prefix (dotty's `AvoidMap.derivedSelect` and `tryWiden`).

use super::class_param::class_param_bounds;
use super::{Avoid, is_path};
use crate::typer::Typer;
use crate::typer::approx::{self, Approx};
use tasty::{Kind, NOTHING, NameId, SymbolId, Type, TypeId};

impl Avoid<'_> {
    /// Approximates a selection such as `x.T` or `x.y.type` whose prefix `x` had to be
    /// approximated (to `p`): by what the member stands for when that is known, as the alias of
    /// `type T = Int`, by the type of a value member where a supertype will do, by the same member
    /// of the approximated prefix if it has one, and by any type at all otherwise.
    pub fn select(
        self,
        t: &mut Typer,
        tpe: TypeId,
        pre: TypeId,
        p: Approx,
        s: SymbolId,
        v: i8,
    ) -> Option<Approx> {
        if p == Approx::Exact(pre) {
            return Some(Approx::Exact(tpe));
        }
        let singleton = matches!(p, Approx::Exact(q) if is_path(t.u, q));
        if !singleton && let Some(r) = self.try_widen(t, tpe, pre, s, v) {
            return r;
        }
        if t.u.symbol(s).kind.is_term() && v > 0 && !singleton {
            return self.term_info(t, pre, s, v);
        }
        let name = t.u.symbol(s).name.clone();
        if t.type_members(p.hi(), &name).is_empty() {
            return Some(approx::empty(t.u, v));
        }
        let hi = t.u.intern_type(Type::Sym(Some(p.hi()), s));
        let lo = match p.lo() {
            NOTHING => NOTHING,
            lo => t.u.intern_type(Type::Sym(Some(lo), s)),
        };
        Some(approx::range(t.u, Approx::Exact(lo), Approx::Exact(hi), v))
    }

    /// Approximates `tpe`, a reference `pre.name` by name, as the reference to the symbol it
    /// resolves to if `pre` mentions a local, as `refined_term` or `refined_type` if it is a
    /// member only a refinement declares.
    pub fn named(self, t: &mut Typer, tpe: TypeId, pre: TypeId, v: i8) -> Option<Approx> {
        if !t.refers_to(pre, self.locals) {
            return Some(Approx::Exact(tpe));
        }
        let Some(s) = t.u.resolve_ref(tpe) else {
            return match *t.u.ty(tpe) {
                Type::TermRef(_, name) => self.refined_term(t, tpe, (pre, name), v),
                Type::TypeRef(_, name) => self.refined_type(t, tpe, (pre, name), v),
                _ => None,
            };
        };
        let resolved = t.u.intern_type(Type::Sym(Some(pre), s));
        self.at(t, resolved, v)
    }

    /// Approximates `x.E`, a type member only a refinement of the type of `x` declares, as `qctx.E`
    /// of `qctx: QCtx { type E >: Q }`: by its alias or bounds unless the prefix stays a path, then
    /// by `E` of that path (dotty's `AvoidMap.derivedSelect` with `tryWiden`).
    fn refined_type(
        self,
        t: &mut Typer,
        tpe: TypeId,
        (pre, name): (TypeId, NameId),
        v: i8,
    ) -> Option<Approx> {
        let info = t.u.refinement_named(pre, name)?;
        let p = self.at(t, pre, v.max(0));
        if p == Some(Approx::Exact(pre)) {
            return Some(Approx::Exact(tpe));
        }
        match p {
            Some(Approx::Exact(q)) if is_path(t.u, q) => {
                Some(Approx::Exact(t.u.intern_type(Type::TypeRef(q, name))))
            }
            _ => self.elsewhere().info(t, info, v),
        }
    }

    /// Approximates `x.a`, a term `a` only a refinement of the type of `x` declares, as the
    /// structural `x.a` of `val x = new Selectable { val a = 1 }`: by the type of `a` where a
    /// supertype will do, by `a` of the approximated prefix if it still declares `a`, and by any
    /// type at all otherwise (dotty's `AvoidMap.derivedSelect` of a refined member).
    fn refined_term(
        self,
        t: &mut Typer,
        tpe: TypeId,
        (pre, name): (TypeId, NameId),
        v: i8,
    ) -> Option<Approx> {
        let info = t.u.term_refinement_named(pre, name)?;
        let info = t.u.by_name(info).unwrap_or(info);
        let p = self.at(t, pre, v.max(0));
        if p == Some(Approx::Exact(pre)) {
            return Some(Approx::Exact(tpe));
        }
        let singleton = matches!(p, Some(Approx::Exact(q)) if is_path(t.u, q));
        if !singleton && (v > 0 || is_path(t.u, info)) {
            return self.elsewhere().at(t, info, v);
        }
        let p = p?;
        if t.u.term_refinement_named(p.hi(), name).is_none() {
            return Some(approx::empty(t.u, v));
        }
        let hi = t.u.intern_type(Type::TermRef(p.hi(), name));
        let lo = match p.lo() {
            NOTHING => NOTHING,
            lo => t.u.intern_type(Type::TermRef(lo, name)),
        };
        Some(approx::range(t.u, Approx::Exact(lo), Approx::Exact(hi), v))
    }

    /// Approximates a selection such as `x.T` whose prefix `x` cannot be approximated: by what the
    /// member stands for when that is known, or by the type of a value member where a supertype
    /// will do; gives up otherwise.
    pub fn select_on_failed(
        self,
        t: &mut Typer,
        tpe: TypeId,
        pre: TypeId,
        s: SymbolId,
        v: i8,
    ) -> Option<Approx> {
        if let Some(r) = self.try_widen(t, tpe, pre, s, v) {
            return r;
        }
        (t.u.symbol(s).kind.is_term() && v > 0).then(|| self.term_info(t, pre, s, v))?
    }

    /// The widened type of term `s` selected on `pre`, approximated.
    fn term_info(self, t: &mut Typer, pre: TypeId, s: SymbolId, v: i8) -> Option<Approx> {
        let info = t.u.term_type(Some(pre), s);
        let info = t.u.widen(info);
        let a = self.elsewhere();
        if t.u.bounds(info).is_some() {
            return a.info(t, info, v);
        }
        a.at(t, info, v)
    }

    /// `tpe`, `pre.s`, replaced by what it is equal to or bounded by, a class type parameter by its
    /// `class_param_bounds` (dotty's `tryWiden` and `expandParam`); `None` if it has no such type,
    /// `Some(None)` if avoiding that fails, also when the bounds of `s` are reached again while
    /// expanding them.
    fn try_widen(
        self,
        t: &mut Typer,
        tpe: TypeId,
        pre: TypeId,
        s: SymbolId,
        v: i8,
    ) -> Option<Option<Approx>> {
        let expanding = [self.expanding, &[s]].concat();
        let cyclic = self.expanding.contains(&s);
        let inner = Avoid { expanding: &expanding, own: Some(s), ..self };
        let a = self.elsewhere();
        match t.u.symbol(s).kind {
            Kind::TypeParam => {
                let (lo, hi) = class_param_bounds(t.u, pre, s)?;
                let arg = if lo == hi { lo } else { t.u.intern_type(Type::Bounds(lo, hi)) };
                let arg = t.resolve_class_params(arg);
                Some(match *t.u.ty(arg) {
                    Type::Bounds(..) if cyclic => None,
                    Type::Bounds(..) => inner.elsewhere().info(t, arg, v),
                    _ => a.at(t, arg, v),
                })
            }
            Kind::Type => {
                let alias = t.u.dealias_step(tpe);
                if alias != tpe {
                    return Some(a.at(t, alias, v));
                }
                let info = t.u.member_info(pre, s);
                let bounds = t.u.bounds(info).is_some();
                bounds.then(|| if cyclic { None } else { inner.info(t, info, v) })
            }
            k if k.is_term() => {
                let info = t.u.term_type(Some(pre), s);
                let info = t.u.by_name(info).unwrap_or(info);
                is_path(t.u, info).then(|| a.at(t, info, v))
            }
            _ => None,
        }
    }
}
