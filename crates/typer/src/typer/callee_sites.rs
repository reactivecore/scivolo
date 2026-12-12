//! The class a call selects its callee from, also read off the typed qualifier where its type
//! rests on no inference, as a call, a chain of calls or `summon[T]`, and plain constructor calls.

use super::Typer;
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::{NodeId, Tree};
use tasty::tags::{ABSTRACT, MACRO, OBJECT, TRAIT};
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Whether `new C(..)` with `arity` arguments calls the only constructor of a class without
    /// type parameters.
    pub fn plain_constructor(&mut self, tpt: NodeId, arity: usize, ctx: Ctx) -> bool {
        let Tree::Ident { name } = *self.ast.tree(tpt) else { return false };
        let text = self.text(name.name).to_owned();
        let Some(c) = self.only_ref(&text, true, ctx) else { return false };
        let class = self.u.symbol(c).kind == Kind::Class;
        if !class || !self.u.type_params(c).is_empty() || !self.is_concrete_class(c) {
            return false;
        }
        matches!(self.class_members(c, nme::CONSTRUCTOR)[..], [init] if self.is_monomorphic(init, arity))
    }

    /// Determines the class and type of qualifier `q` of a call `q.m(..)` from its last typed tree
    /// (`typed_qualifiers`): `this`, `new C`, a literal, a reference or application
    /// `is_plain_tree` or `is_written_call` accepts whose qualifiers are such trees, as
    /// `b().self()` or `new Box[Int]`, or the expansion of a transparent inline call with written
    /// type arguments whose type is the call's, as `summon[Box]`; `callee_class_site` of its type.
    pub fn qualifier_site(&mut self, q: NodeId, unit_only: bool) -> Option<(SymbolId, TypeId)> {
        let typed = *self.typed_qualifiers.get(&q)?;
        if !self.is_fixed_qualifier(typed) {
            return None;
        }
        let tpe = self.tpd.tpe(typed);
        let site = self.u.widen(tpe);
        self.callee_class_site(site, unit_only)
    }

    /// Drops the typed tree recorded for `qualifier`, for which view `qual` was chosen, and gives
    /// `qual`.
    pub fn viewed_qualifier(&mut self, qualifier: NodeId, qual: TNodeId) -> TNodeId {
        self.typed_qualifiers.remove(&qualifier);
        qual
    }

    /// Determines the class whose members a selection from term `s` finds, with its type: an
    /// object's class, or the `callee_class_site` of a value or parameter whose type is settled.
    pub fn callee_site(&mut self, s: SymbolId, unit_only: bool) -> Option<(SymbolId, TypeId)> {
        if self.u.symbol(s).flags.has(OBJECT) {
            let class = self.u.module_class(s)?;
            return Some((class, crate::defn::type_ref(self.u, s)));
        }
        if !matches!(self.u.symbol(s).kind, Kind::Val | Kind::Param) || !self.type_is_settled(s) {
            return None;
        }
        self.complete(s);
        let site = self.u.info(s);
        let site = self.u.widen(site);
        self.callee_class_site(site, unit_only)
    }

    /// Whether `new` may instantiate class `c`: neither abstract nor a trait.
    pub fn is_concrete_class(&self, c: SymbolId) -> bool {
        let flags = self.u.symbol(c).flags;
        !flags.has(ABSTRACT) && !flags.has(TRAIT)
    }

    /// Determines the class of `site`, a fully defined class type, of the unit if `unit_only`, with
    /// `site`.
    pub fn callee_class_site(&mut self, site: TypeId, unit_only: bool) -> Option<(SymbolId, TypeId)> {
        let dealiased = self.u.dealias(site);
        let class = self.types().direct_class(dealiased)?;
        let unit_class = self.syms.flags.contains_key(&class) && !self.u.is_module_class(class);
        let defined = self.types().is_fully_defined(site);
        ((unit_class || !unit_only) && defined).then_some((class, site))
    }

    /// Whether dotty gives typed qualifier `t` the type the typer does (`qualifier_site`).
    pub fn is_fixed_qualifier(&mut self, t: TNodeId) -> bool {
        match *self.tpd.tree(t) {
            T::This { .. } | T::New { .. } | T::Literal { .. } => true,
            T::Inlined { call: Some(call), .. } => {
                let same = self.tpd.tpe(t) == self.tpd.tpe(call);
                same && self.is_fixed_expansion(call)
            }
            T::Ident { .. } | T::Select { .. } | T::Apply { .. } | T::TypeApply { .. } => {
                (self.is_plain_tree(t) || self.is_written_call(t)) && self.is_fixed_prefix(t)
            }
            _ => false,
        }
    }

    /// Whether transparent inline call `call`, not a macro, has its type arguments written, or
    /// none, and a qualifier `is_fixed_qualifier` accepts, if any.
    fn is_fixed_expansion(&mut self, call: TNodeId) -> bool {
        let Some(m) = self.tpd.sym(self.tpd.meth_part(call)) else { return false };
        let written = match *self.tpd.tree(self.tpd.strip_apply(call)) {
            T::TypeApply { args, .. } => {
                self.tpd.items(args).iter().all(|&a| !self.tpd.span(a).is_synthetic())
            }
            _ => {
                let info = self.u.info(m);
                !matches!(self.u.ty(info), Type::Poly { .. })
            }
        };
        !self.u.symbol(m).flags.has(MACRO) && written && self.is_fixed_prefix(call)
    }

    /// Whether the qualifier of the method `t` applies, if any, is a fixed qualifier.
    fn is_fixed_prefix(&mut self, t: TNodeId) -> bool {
        match *self.tpd.tree(self.tpd.meth_part(t)) {
            T::Select { qualifier, .. } => self.is_fixed_qualifier(qualifier),
            _ => true,
        }
    }
}
