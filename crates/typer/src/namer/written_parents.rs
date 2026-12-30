//! The classes written as the parents of a class of a run with Java sources.

use crate::ctx::{Ctx, Mode};
use crate::typer::{Typer, trial::Trial};
use syntax::ast::{NodeId, Tree};
use tasty::SymbolId;

impl Typer<'_> {
    /// Records the classes the parent trees `parents` of class `cls` name and completes them, if
    /// the run has Java sources: `Base` and `Tr` of `class Mid extends Base with Tr[J]`, for a Java
    /// class `J extends Mid` that names a class it inherits from `Base` and is read for `Tr[J]`,
    /// before the parents of `Mid` are entered.
    pub fn record_written_parents(&mut self, cls: SymbolId, parents: &[NodeId], ctx: Ctx) {
        if self.u.java_sources().is_none_or(|sources| sources.files().is_empty()) {
            return;
        }
        let ctx = ctx.with_mode(ctx.mode.with(Mode::PENDING_CLASSES));
        let mut written = Vec::new();
        for &parent in parents {
            let tpt = self.parent_tpt(parent);
            let Some(name) = self.class_name_tree(tpt) else { continue };
            let trial = Trial::start(self);
            let typed = self.typed_type(name, ctx);
            trial.rollback(self);
            let tpe = self.tpd.tpe(typed);
            let tpe = self.u.dealias(tpe);
            if let Some(class) = self.u.class_symbol(tpe).filter(|&class| class != cls) {
                self.u.record_written_parent(cls, class);
                written.push(class);
            }
        }
        written.into_iter().for_each(|class| self.complete(class));
    }

    /// The name or selection parent type tree `tpt` applies to type arguments, or is.
    fn class_name_tree(&self, tpt: NodeId) -> Option<NodeId> {
        match *self.ast.tree(tpt) {
            Tree::AppliedTypeTree { tpt, .. } => self.class_name_tree(tpt),
            Tree::Ident { .. } | Tree::Select { .. } => Some(tpt),
            _ => None,
        }
    }
}
