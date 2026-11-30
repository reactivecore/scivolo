//! Implicit arguments that no implicit can supply.

use super::Typer;
use super::implicits::SYNTHESIZED;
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

    /// Whether `unsuppliable` holds in the code of `typeChecks`, where no message shows whether
    /// an implicit of `ctx` may be converted to `formal`.
    pub fn unsupplied_in_checked_code(
        &mut self,
        formal: TypeId,
        meth_tree: (Option<SymbolId>, TNodeId),
        ctx: Ctx,
    ) -> bool {
        if self.checked_code.is_none() || !self.searched_for_unsupplied(formal, meth_tree, ctx) {
            return false;
        }
        let Some(c) = self.searched_class(formal) else { return false };
        self.suppliers(formal, c, ctx).is_some_and(|s| s.found.is_empty())
    }

    /// The one implicit that may supply `formal` where `unsuppliable` decides but one implicit of
    /// `ctx` or of the implicit scope of `formal` may supply it.
    pub fn sole_supplier(
        &mut self,
        formal: TypeId,
        meth_tree: (Option<SymbolId>, TNodeId),
        ctx: Ctx,
    ) -> Option<SymbolId> {
        if !self.searched_for_unsupplied(formal, meth_tree, ctx) {
            return None;
        }
        let c = self.searched_class(formal)?;
        let suppliers = self.suppliers(formal, c, ctx)?;
        match suppliers.found[..] {
            [(s, true)] if !suppliers.convertible => Some(s),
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

    /// Whether a missing argument of type `formal` for method `meth` applied in `tree` is one
    /// `unsuppliable` decides: not of an implicit method, of an extension method only where no
    /// view may give its receiver its name, not by name, fully defined, of no object's class, in
    /// a unit and `typeChecks` code that derive no instance.
    pub fn searched_for_unsupplied(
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
            || !self.is_fully_defined(formal)
            || self.types().direct_class(formal).is_some_and(|c| self.u.is_module_class(c))
        {
            return false;
        }
        let derives = |ast: &Ast, n: NodeId| matches!(ast.tree(n), Tree::Template { derived: Some(_), .. });
        let checked_derives =
            self.checked_code.is_some_and(|(root, _)| self.ast.exists_subtree(root, &derives));
        !self.ast.exists_subtree(self.unit, &derives) && !checked_derives
    }

    /// The class of `formal` if it is a class type the search answers by candidates alone: not
    /// an object's class, a function, nor one the compiler synthesizes.
    fn searched_class(&mut self, formal: TypeId) -> Option<SymbolId> {
        let c = self.types().direct_class(formal)?;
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
        self.suppliers(formal, c, ctx).is_some_and(|s| s.found.is_empty() && !s.convertible)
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
