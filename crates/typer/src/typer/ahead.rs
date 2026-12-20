//! Trees typed ahead of the typing that reaches them, and typed trees spliced into untyped ones.

use super::Typer;
use crate::ctx::Ctx;
use crate::symbols::Completion;
use crate::tpd::TNodeId;
use syntax::ast::{NodeId, Tree};
use tasty::SymbolId;

impl Typer<'_> {
    /// Records `typed` as the tree of `id` typed ahead in `ctx`.
    pub fn typed_ahead(&mut self, id: NodeId, typed: TNodeId, ctx: Ctx) {
        let entries = self.shared_trees.ahead.entry(id).or_default();
        entries.retain(|&(owner, _)| owner != ctx.owner);
        entries.push((ctx.owner, typed));
    }

    /// The tree typed for `id` ahead of typing it with the owner of `ctx`, or the typed tree it
    /// stands for.
    pub fn ready(&mut self, id: NodeId, ctx: Ctx) -> Option<TNodeId> {
        self.typed_ahead_tree(id, ctx).or_else(|| self.splice_tree(id, ctx))
    }

    /// The tree typed for `id` ahead of typing it with the owner of `ctx`.
    pub fn typed_ahead_tree(&mut self, id: NodeId, ctx: Ctx) -> Option<TNodeId> {
        let entries = self.shared_trees.ahead.get_mut(&id)?;
        let i = entries.iter().position(|&(owner, _)| owner == ctx.owner)?;
        let (_, t) = entries.remove(i);
        if entries.is_empty() {
            self.shared_trees.ahead.remove(&id);
        }
        Some(t)
    }

    /// The typed tree `id` stands for, owned by the owner of `ctx`.
    pub fn splice_tree(&mut self, id: NodeId, ctx: Ctx) -> Option<TNodeId> {
        let &t = self.splices.get(&id)?;
        self.tpd.get_mut(t).span = self.ast.span(id);
        if let Some(&owner) = self.splice_owners.get(&id)
            && owner != ctx.owner
        {
            self.change_owners(t, owner, ctx.owner);
        }
        self.accessor_tpt_typed(id, t, ctx);
        Some(t)
    }

    /// Whether type tree `tpt` is left to inference: empty, and not standing for a typed tree.
    pub fn is_inferred_tpt(&self, tpt: NodeId) -> bool {
        matches!(self.ast.tree(tpt), syntax::ast::Tree::TypeTree) && !self.splices.contains_key(&tpt)
    }

    /// Completes script term `sym` if it is not completed yet and declares its type, so that
    /// completing it types no right-hand side.
    pub fn complete_declared(&mut self, sym: SymbolId) {
        let Some(&Completion::Pending { tree, .. }) = self.syms.completions.get(&sym) else { return };
        let (Tree::ValDef { tpt, .. } | Tree::DefDef { tpt, .. }) = *self.ast.tree(tree) else { return };
        if !self.is_inferred_tpt(tpt) {
            self.complete(sym);
        }
    }
}
