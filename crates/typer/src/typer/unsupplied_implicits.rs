//! Implicit arguments that no implicit can supply.

use super::Typer;
use super::implicits::{SYNTHESIZED, class_through_opaque, not_given_arg};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{Ast, NodeId, Tree};
use tasty::tags::{EXTENSION, GIVEN, IMPLICIT};
use tasty::{SymbolId, Type, TypeId};

/// The classes whose instances dotty's typer makes besides those of `SYNTHESIZED`.
const CAPABILITIES: &[&str] = &["scala.CanThrow"];

impl Typer<'_> {
    /// Whether no implicit can have type `formal`, searched in `ctx` for method `meth` applied in
    /// `tree`, not an implicit, an extension method only where no view may give its receiver its
    /// name: a fully defined class type, not a function nor one the compiler synthesizes, in a
    /// unit and `typeChecks` code that derive no instance, where no implicit of the unit, of `ctx`
    /// or of the implicit scope of `formal` may supply it (`suppliers`) and no implicit of `ctx`
    /// may be converted to it.
    pub fn unsuppliable(&mut self, formal: TypeId, meth_tree: (Option<SymbolId>, TNodeId), ctx: Ctx) -> bool {
        if !self.searched_for_unsupplied(formal, meth_tree, ctx) {
            return false;
        }
        let Some(c) = self.searched_class(formal) else { return false };
        self.no_implicit_supplies(formal, c, ctx)
    }

    /// Determines whether no implicit supplies `formal` in the code of `typeChecks`, and if so
    /// whether `typeCheckErrors` may list dotty's message for it: `Some(true)` where
    /// `unsuppliable` holds (no message shows whether an implicit of `ctx` may be converted to
    /// `formal`), `Some(false)` where the one candidate fails on its `NotGiven` argument
    /// (`negation_given`) or an implicit dotty's message suggests to import may supply it, whose
    /// messages dotty words otherwise.
    pub fn unsupplied_in_checked_code(
        &mut self,
        formal: TypeId,
        meth_tree: (Option<SymbolId>, TNodeId),
        ctx: Ctx,
    ) -> Option<bool> {
        if self.checked_code.is_none() || !self.searched_for_unsupplied(formal, meth_tree, ctx) {
            return None;
        }
        let c = self.searched_class(formal)?;
        let suppliers = self.suppliers(formal, c, ctx)?;
        match suppliers.found[..] {
            [] => Some(suppliers.bounded.is_empty() && !suppliers.suggested),
            [(s, true)] if self.negation_given(s, meth_tree.1, ctx) => Some(false),
            _ => None,
        }
    }

    /// Whether candidate `s`, a monomorphic given or implicit method, takes a `NotGiven[X]` first
    /// whose `X` an implicit of `ctx` supplies at `tree`, as `given (using NotGiven[Ox]): Scope`
    /// inside `supervised { ... }`, which gives an `Ox`: the candidate cannot supply its type.
    fn negation_given(&mut self, s: SymbolId, tree: TNodeId, ctx: Ctx) -> bool {
        let info = self.u.info(s);
        let Some(m) = self.u.method(info).filter(|m| m.implicit) else { return false };
        let Some(&first) = m.param_types().first() else { return false };
        let Some(negated) = not_given_arg(&mut self.types(), first) else { return false };
        if !self.is_fully_defined(negated) {
            return false;
        }
        let at = self.tpd.span(tree);
        matches!(self.implicit_exists(negated, at, ctx, 1), Ok(true))
    }

    /// The one implicit that may supply `formal` where `unsuppliable` decides but one implicit of
    /// `ctx` or of the implicit scope of `formal` may supply it, with whether it may only with type
    /// arguments outside its bounds (`Suppliers::bounded`).
    pub fn sole_supplier(
        &mut self,
        formal: TypeId,
        meth_tree: (Option<SymbolId>, TNodeId),
        ctx: Ctx,
    ) -> Option<(SymbolId, bool)> {
        if !self.searched_for_unsupplied(formal, meth_tree, ctx) {
            return None;
        }
        let c = self.searched_class(formal)?;
        let suppliers = self.suppliers(formal, c, ctx).filter(|s| !s.suggested)?;
        match (&suppliers.found[..], &suppliers.bounded[..]) {
            (&[(s, true)], []) if !suppliers.convertible => Some((s, false)),
            (&[], &[s]) if !suppliers.convertible => Some((s, true)),
            _ => None,
        }
    }

    /// Whether no implicit can supply `formal`, a fully defined type searched in `ctx` as an
    /// argument of an implicit, as `unsuppliable` decides.
    pub fn unsuppliable_nested(&mut self, formal: TypeId, ctx: Ctx) -> bool {
        if self.u.by_name(formal).is_some() || !self.is_fully_defined(formal) {
            return false;
        }
        let Some(c) = self.searched_class(formal) else { return false };
        self.no_implicit_supplies(formal, c, ctx)
    }

    /// Whether `unsuppliable` holds for `formal` but for the compiler synthesizing instances of
    /// its class, as for `Mirror.Of[T]`.
    pub fn unsuppliable_but_synthesized(
        &mut self,
        formal: TypeId,
        meth_tree: (Option<SymbolId>, TNodeId),
        ctx: Ctx,
    ) -> bool {
        if !self.searched_for_unsupplied(formal, meth_tree, ctx) {
            return false;
        }
        let mut base = self.u.dealias(formal);
        while let Type::Refined(parent, ..) = *self.u.ty(base) {
            base = self.u.dealias(parent);
        }
        let Some(c) = self.types().direct_class(base) else { return false };
        self.no_implicit_supplies(formal, c, ctx)
    }

    /// Whether no implicit can have type `formal`, which has open type variables, as
    /// `unsuppliable` decides for a fully defined one.
    pub fn unsuppliable_open(
        &mut self,
        formal: TypeId,
        meth_tree: (Option<SymbolId>, TNodeId),
        ctx: Ctx,
    ) -> bool {
        !self.open_vars(formal).is_empty()
            && self.searched_for_open(formal, meth_tree, ctx)
            && self.searched_class(formal).is_some_and(|c| self.no_implicit_supplies(formal, c, ctx))
    }

    /// Whether a missing argument of type `formal` for method `meth` applied in `tree` is one
    /// `unsuppliable` decides: fully defined and one `searched_for_open` accepts.
    pub fn searched_for_unsupplied(
        &mut self,
        formal: TypeId,
        meth_tree: (Option<SymbolId>, TNodeId),
        ctx: Ctx,
    ) -> bool {
        self.is_fully_defined(formal) && self.searched_for_open(formal, meth_tree, ctx)
    }

    /// Whether a missing argument of type `formal` for method `meth` applied in `tree` is not of
    /// an implicit method, of an extension method only where no view may give its receiver its
    /// name, not by name, of no object's class, in a unit and `typeChecks` code that derive no
    /// instance.
    fn searched_for_open(
        &mut self,
        formal: TypeId,
        (meth, tree): (Option<SymbolId>, TNodeId),
        ctx: Ctx,
    ) -> bool {
        let Some(m) = meth else { return false };
        let flags = self.u.symbol(m).flags;
        if [GIVEN, IMPLICIT].into_iter().any(|f| flags.has(f))
            || flags.has(EXTENSION) && !self.unviewed_receiver(tree, m, ctx)
            || self.u.by_name(formal).is_some()
            || self.types().direct_class(formal).is_some_and(|c| self.u.is_module_class(c))
        {
            return false;
        }
        self.derives_nothing()
    }

    /// Whether no implicit can supply `formal`, searched by `summonInline` in `ctx`, as
    /// `unsuppliable_nested` decides, in a unit and `typeChecks` code that derive no instance.
    pub fn summon_unsupplied(&mut self, formal: TypeId, ctx: Ctx) -> bool {
        self.derives_nothing() && self.unsuppliable_nested(formal, ctx)
    }

    /// Whether neither the unit nor the code of `typeChecks` derives an instance.
    pub fn derives_nothing(&self) -> bool {
        let derives = |ast: &Ast, n: NodeId| matches!(ast.tree(n), Tree::Template { derived: Some(_), .. });
        let checked_derives =
            self.checked_code.is_some_and(|(root, _)| self.ast.exists_subtree(root, &derives));
        !self.ast.exists_subtree(self.unit, &derives) && !checked_derives
    }

    /// The class of `formal`, or of the right-hand side of `formal` as an opaque type, if it is a
    /// class type the search answers by candidates alone: not an object's class, a function, nor
    /// one the compiler synthesizes.
    pub fn searched_class(&mut self, formal: TypeId) -> Option<SymbolId> {
        let c = class_through_opaque(self, formal)?;
        let name = self.u.full_name(c);
        let function = name.starts_with("scala.Function") || name.starts_with("scala.ContextFunction");
        let special = function
            || self.u.is_module_class(c)
            || self.u.linearization(c).into_iter().any(|b| {
                let name = self.u.full_name(b);
                SYNTHESIZED.contains(&name.as_str()) || CAPABILITIES.contains(&name.as_str())
            });
        (!special).then_some(c)
    }

    /// Whether no implicit may supply `formal` of class `c` searched in `ctx` and no implicit of
    /// `ctx` may be converted to it.
    fn no_implicit_supplies(&mut self, formal: TypeId, c: SymbolId, ctx: Ctx) -> bool {
        self.suppliers(formal, c, ctx)
            .is_some_and(|s| s.found.is_empty() && s.bounded.is_empty() && !s.convertible && !s.suggested)
    }

    /// Whether extension method `m`, applied in `tree` to its receiver, is a call that no implicit
    /// view or extension method of the implicit scope may replace for the receiver's type.
    fn unviewed_receiver(&mut self, tree: TNodeId, m: SymbolId, ctx: Ctx) -> bool {
        let T::Apply { args, .. } = *self.tpd.tree(tree) else { return false };
        let [receiver] = self.tpd.items(args)[..] else { return false };
        let tpe = self.tpd.tpe(receiver);
        let Some((q, site)) = self.member_site(tpe) else { return false };
        let name = self.u.symbol(m).name.clone();
        !self.may_view_member(q, site, &name, ctx)
    }
}
