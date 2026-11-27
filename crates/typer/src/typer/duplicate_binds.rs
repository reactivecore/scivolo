// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The check of a case pattern for binds of one name (dotty's `indexPattern`).

use super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::TName;

impl Typer<'_> {
    /// Reports each bind in pattern `t`, children first, of a name in `seen`, and adds the others'
    /// names to `seen` (the check of dotty's `indexPattern`).
    pub fn check_duplicate_binds(&mut self, t: TNodeId, seen: &mut Vec<TName>) {
        for c in self.tpd.children(t) {
            self.check_duplicate_binds(c, seen);
        }
        let T::Bind { name, .. } = *self.tpd.tree(t) else { return };
        if seen.contains(&name) {
            let msg = super::errors::duplicate_bind(self.text(name.name));
            self.error_at(self.tpd.span(t), msg);
        } else {
            seen.push(name);
        }
    }
}
