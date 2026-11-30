// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala

use super::Typer;
use super::overloads::ArgMatch;
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{NodeId, Tree};
use tasty::TypeId;

impl Typer<'_> {
    /// Gives the function part of the body of the eta-expansion of `tree` with parameters of
    /// types `params`: `tree` itself, or, if it selects a method that does not take such
    /// arguments, the selection again over its typed qualifier, as `"ab".contains` for an
    /// expected `Char => Boolean`, so that the call converts the qualifier to a type whose member
    /// applies (dotty's `tryWithImplicitOnQualifier` on the expanded body).
    pub fn eta_body_fun(&mut self, tree: TNodeId, params: Option<Vec<TypeId>>, ctx: Ctx) -> NodeId {
        let reselected = params.and_then(|params| self.reselected(tree, &params, ctx));
        let fun = reselected.unwrap_or_else(|| self.spliced(tree));
        self.splice_owners.insert(fun, ctx.owner);
        fun
    }

    fn reselected(&mut self, tree: TNodeId, params: &[TypeId], ctx: Ctx) -> Option<NodeId> {
        let T::Select { qualifier, name } = *self.tpd.tree(tree) else { return None };
        let sym = self.tpd.sym(tree)?;
        let prefix = self.tpd.tpe(qualifier);
        let cap = ArgMatch::CompatibleCap;
        let (applies, _, _) = self.speculatively(|t| t.applicable(sym, Some(prefix), params, true, cap, ctx));
        if applies != Some(false) {
            return None;
        }
        let qualifier = self.spliced(qualifier);
        self.splice_owners.insert(qualifier, ctx.owner);
        let select = self.ast.node(Tree::Select { qualifier, name });
        self.ast.with_span(select, self.tpd.span(tree));
        Some(select)
    }
}
