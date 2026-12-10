//! Whether a `derives` clause of the unit or of the code of `typeChecks` may give an implicit
//! that a search sees.

use super::Typer;
use crate::ctx::Ctx;
use syntax::ast::{Ast, NodeId, Span, Tree};

impl Typer<'_> {
    /// Determines whether no `derives` clause may give an implicit to a search in `ctx`: neither
    /// the code of `typeChecks` nor the unit has one, but in a block apart from the search, as
    /// `case class L(i: Int) derives Schema` in the body of another test, whose instance only that
    /// block sees and whose class no type outside it names.
    pub fn derives_nothing(&self, ctx: Ctx) -> bool {
        let checked_derives =
            self.checked_code.is_some_and(|(root, _)| self.ast.exists_subtree(root, &derives));
        if checked_derives {
            return false;
        }

        let site = self.search_site(ctx);
        let apart = |ast: &Ast, n: NodeId| {
            let span = ast.span(n);
            matches!(ast.tree(n), Tree::Block { .. })
                && span.is_source_derived()
                && site.is_some_and(|s| span.end() <= s.start() || s.end() <= span.start())
                && !ast.exists_subtree(n, &|a, d| derives(a, d) && !span.contains(a.span(d)))
        };
        let hits = self.ast.subtrees(self.unit, &|ast, n| derives(ast, n) || apart(ast, n));
        hits.into_iter().all(|n| !derives(self.ast, n))
    }

    /// Finds the span of the definition in the unit nearest around a search in `ctx`.
    fn search_site(&self, ctx: Ctx) -> Option<Span> {
        let mut owner = Some(ctx.owner);
        while let Some(o) = owner {
            if let Some(&def) = self.syms.def_trees.get(&o) {
                let span = self.ast.span(def);
                let plain = span.is_source_derived() && !span.is_in_other_source() && !span.is_inlined_call();
                return plain.then_some(span);
            }
            owner = self.u.symbol(o).owner;
        }
        None
    }
}

/// Whether tree `n` is a template with a `derives` clause.
fn derives(ast: &Ast, n: NodeId) -> bool {
    matches!(ast.tree(n), Tree::Template { derived: Some(_), .. })
}
