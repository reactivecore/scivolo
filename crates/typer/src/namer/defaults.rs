// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//! The result types of default getters, `m$default$N`: the type of `m`'s parameter `N` (dotty's
//! `defaultParamType` in `Namer.inferredResultType`).

use crate::tpd::TNodeId;
use crate::typer::Typer;
use names::{name_kinds, nme};
use syntax::ast::{Span, flags as f};
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// The type of the parameter default getter `getter` supplies, if it is one, and that type
    /// with references to the method's value parameters approximated (dotty's
    /// `expectedDefaultArgType`); references to the method's type parameters become references
    /// to the getter's same-named ones, those without one approximated too; none unless one
    /// method of the name in the class or block of the getter has defaults, a retracted synthetic
    /// one counted for a getter of the user, which dotty completes first.
    pub fn default_param_type(&mut self, getter: SymbolId) -> Option<(TypeId, TypeId)> {
        let name = self.u.symbol(getter).name.clone();
        let (method, index) = name.rsplit_once(name_kinds::DEFAULT_GETTER)?;
        let index: usize = index.parse().ok()?;
        let owner = self.u.symbol(getter).owner?;
        let mut candidates: Vec<SymbolId> = match self.u.symbol(owner).is_class() {
            true => self.u.symbol(owner).decls.clone(),
            false => self.levels.scope_of(getter).iter().map(|&(_, s)| s).collect(),
        };
        if !self.syms.flags.get(&getter).is_some_and(|fl| fl.is(f::SYNTHETIC)) {
            candidates.extend(self.syms.retracted.iter().filter(|&&d| self.u.symbol(d).owner == Some(owner)));
        }
        candidates.retain(|&d| self.u.symbol(d).kind == Kind::Def && self.u.symbol(d).name == method);
        candidates.extend(self.constructor_of_companion(owner, method));
        let mut with_defaults = Vec::new();
        for m in candidates {
            self.complete(m);
            let params: Vec<SymbolId> = self
                .u
                .symbol(m)
                .decls
                .iter()
                .copied()
                .filter(|&p| self.u.symbol(p).kind == Kind::Param)
                .collect();
            if params.iter().any(|p| self.syms.flags.get(p).is_some_and(|fl| fl.is(f::HAS_DEFAULT))) {
                with_defaults.push((m, params));
            }
        }
        let [(m, params)] = &with_defaults[..] else { return None };
        let &param = params.get(index.checked_sub(1)?)?;
        let info = self.u.info(param);
        let info = self.reveal_into(info);
        let exact = self.with_getter_type_params(info, *m, getter);
        let approx = value_params_approximated(self.u, exact, *m);
        let pt = if approx != exact && self.is_context_function_type(approx) { exact } else { approx };
        Some((exact, pt))
    }

    /// `default_param_type` of `getter` with by-name types replaced by their results (dotty's
    /// `widenExpr`), and whether it was by-name.
    pub fn default_param_proto(&mut self, getter: SymbolId) -> (Option<(TypeId, TypeId)>, bool) {
        let Some((exact, pt)) = self.default_param_type(getter) else { return (None, false) };
        let types = self.u.types();
        match (*types.get(exact), *types.get(pt)) {
            (Type::ByName(e), Type::ByName(p)) => (Some((e, p)), true),
            _ => (Some((exact, pt)), false),
        }
    }

    /// The type of a default getter whose right-hand side conforms to its parameter's type `d`:
    /// `d @uncheckedVariance`, `Unit` as itself (dotty's `dealiasIfUnit`).
    pub fn default_getter_type(&mut self, d: TypeId) -> TypeId {
        if self.u.class_symbol(d) == Some(self.defn.unit) {
            return crate::defn::type_ref(self.u, self.defn.unit);
        }
        match self.resolve_full_name("scala.annotation.unchecked.uncheckedVariance", true) {
            Some(c) => {
                let annot = crate::defn::type_ref(self.u, c);
                self.u.intern_type(Type::Annotated(d, annot))
            }
            None => d,
        }
    }

    /// Positions the `@uncheckedVariance` of type tree `tpt`, of the result type of default getter
    /// `getter` of this unit or of a value lifted from a call of it, at the point of the getter's
    /// definition (dotty's `Annotation(UncheckedVarianceAnnot, sym.span)` in
    /// `Namer.inferredResultType`, the annotation of the getter's type wherever it is used).
    pub fn place_default_getter_annotation(&mut self, getter: SymbolId, tpt: TNodeId) {
        let Type::Annotated(_, annot) = *self.u.ty(self.tpd.tpe(tpt)) else { return };
        let Some(&def) = self.syms.def_trees.get(&getter) else { return };
        let span = self.ast.span(def);
        if span.exists()
            && self.u.symbol(getter).name.contains(name_kinds::DEFAULT_GETTER)
            && self.u.is_class_named(annot, crate::defn::UNCHECKED_VARIANCE)
        {
            self.tpd.set_annotation_span(tpt, Span::at(span.point()));
        }
    }

    /// The constructors of the class `owner`, an object, accompanies, for `<init>`'s default
    /// getters, which live in the companion.
    fn constructor_of_companion(&mut self, owner: SymbolId, method: &str) -> Vec<SymbolId> {
        let primary = if method == nme::CONSTRUCTOR { self.companion_constructor(owner) } else { None };
        let class = primary.and_then(|p| self.u.symbol(p).owner);
        class.map(|c| self.u.decls_named(c, nme::CONSTRUCTOR)).unwrap_or_default()
    }

    /// `t` with its references to type parameters of method `sym` made wildcards of their bounds
    /// (dotty's `wildApprox`); `None` if the bounds of one of them refer to such a parameter.
    pub fn own_type_params_approximated(&mut self, t: TypeId, sym: SymbolId) -> Option<TypeId> {
        let mut dependent = false;
        let approximated = self.u.map_type(t, &mut |u, x| {
            let Some((None, s)) = u.sym_ref(x) else { return None };
            if !is_type_param_of(u, s, sym) {
                return None;
            }
            if unbounded(u, s) {
                return Some(u.intern_type(Type::Wildcard(None)));
            }
            let info = u.info(s);
            let Some((lo, hi)) = u.bounds(info) else {
                dependent = true;
                return None;
            };
            dependent |= u.any_part(info, &mut |u, part| {
                u.sym_ref(part).is_some_and(|(p, b)| p.is_none() && is_type_param_of(u, b, sym))
            });
            let bounds = u.intern_type(Type::Bounds(lo, hi));
            Some(u.intern_type(Type::Wildcard(Some(bounds))))
        });
        (!dependent).then_some(approximated)
    }

    /// Whether `t` refers to a type parameter of method `sym`.
    pub fn mentions_own_type_params(&mut self, t: TypeId, sym: SymbolId) -> bool {
        self.u.any_part(t, &mut |u, x| {
            let Some((None, s)) = u.sym_ref(x) else { return false };
            u.symbol(s).owner == Some(sym) && u.symbol(s).kind == Kind::TypeParam
        })
    }

    /// `t` with references to the type parameters of `method` made references to the same-named
    /// type parameters of `getter`.
    fn with_getter_type_params(&mut self, t: TypeId, method: SymbolId, getter: SymbolId) -> TypeId {
        let getter_tparams: Vec<SymbolId> = self.u.symbol(getter).decls.clone();
        self.u.map_type(t, &mut |u, x| {
            let Some((None, s)) = u.sym_ref(x) else { return None };
            if u.symbol(s).owner != Some(method) || u.symbol(s).kind != Kind::TypeParam {
                return None;
            }
            let own = getter_tparams.iter().find(|&&g| u.symbol(g).name == u.symbol(s).name)?;
            Some(u.intern_type(Type::Sym(None, *own)))
        })
    }
}

/// Whether `s` is a type parameter of method `method`.
fn is_type_param_of(u: &tasty::Universe, s: SymbolId, method: SymbolId) -> bool {
    u.symbol(s).owner == Some(method) && u.symbol(s).kind == Kind::TypeParam
}

/// Whether type parameter `s` has the bounds `Nothing` and `Any`.
fn unbounded(u: &mut tasty::Universe, s: SymbolId) -> bool {
    let info = u.info(s);
    let (nothing, any) = (u.defn().nothing, u.defn().any);
    u.bounds(info)
        .is_some_and(|(lo, hi)| u.class_symbol(lo) == Some(nothing) && u.class_symbol(hi) == Some(any))
}

/// `t` with references to the value parameters of `method` made wildcards bounded by their types,
/// references to its type parameters without bounds made wildcards, selections on such a wildcard
/// made wildcards and annotations dropped (dotty's `wildApprox` of a `TermParamRef`, a
/// `TypeParamRef` and an `AnnotatedType`).
fn value_params_approximated(u: &mut tasty::Universe, t: TypeId, method: SymbolId) -> TypeId {
    u.map_type(t, &mut |u, x| match *u.ty(x) {
        Type::Annotated(t, _) => Some(value_params_approximated(u, t, method)),
        Type::Sym(None, s) if u.symbol(s).owner == Some(method) && u.symbol(s).kind == Kind::TypeParam => {
            unbounded(u, s).then(|| u.intern_type(Type::Wildcard(None)))
        }
        Type::Sym(None, s) if u.symbol(s).owner == Some(method) && u.symbol(s).kind == Kind::Param => {
            let info = u.info(s);
            let hi = value_params_approximated(u, info, method);
            let bounds = u.intern_type(Type::Bounds(tasty::NOTHING, hi));
            Some(u.intern_type(Type::Wildcard(Some(bounds))))
        }
        Type::TypeRef(p, _) | Type::TermRef(p, _) | Type::Sym(Some(p), _) => {
            let p1 = value_params_approximated(u, p, method);
            matches!(u.ty(p1), Type::Wildcard(_)).then(|| u.intern_type(Type::Wildcard(None)))
        }
        _ => None,
    })
}
