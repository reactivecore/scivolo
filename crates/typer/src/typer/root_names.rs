// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//! Definitions named `_root_` and the members of `_root_`.

use super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::{NodeId, Span, TName};
use tasty::{Kind, SymbolId};

impl Typer<'_> {
    /// Reports value or method definition `id` of the name `_root_` (dotty's `checkNonRootName`).
    pub fn check_non_root_name(&mut self, id: NodeId, name: TName) {
        if self.text(name.name) != nme::ROOT_PKG {
            return;
        }
        let point = self.ast.span(id).point();
        let end = point + nme::ROOT_PKG.len() as u32;
        self.error_at(Span::new(point, end, point), "Illegal use of root package name.");
    }

    /// Keeps of `members`, selected from `qual`, the packages if `qual` is `_root_`, which has no
    /// member of the empty package.
    pub fn retain_root_members(&self, qual: TNodeId, members: &mut Vec<SymbolId>) {
        if let T::Ident { name } = *self.tpd.tree(qual)
            && self.text(name.name) == nme::ROOT_PKG
            && self.tpd.sym(qual) == Some(self.u.root())
        {
            members.retain(|&m| self.u.symbol(m).kind == Kind::Package);
        }
    }
}
