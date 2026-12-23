//! The classes an inline expansion defines, checked as dotty's phases after the typer check them.

use super::Inlining;
use crate::tpd::{TNodeId, Tree as T};
use tasty::{Kind, SymbolId};

impl Inlining<'_> {
    /// Reports the members of each class that expansion `r` of the outermost inline call defines,
    /// those of nested inline calls and macro results included, that clash after erasure (E120)
    /// at that call, as dotty's `ElimErasedValueType` does for a local class of an inline method
    /// or a quote whose members mention its type parameter, once it is bound
    /// (scala/scala3#25245).
    pub fn check_expanded_classes(&mut self, r: TNodeId) {
        let mut classes = Vec::new();
        self.collect_classes(r, &mut classes);
        if !classes.is_empty() {
            let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
            self.host.check_expanded_classes(lent, &classes, self.outermost_span);
        }
    }

    /// Adds the classes defined in `t` to `out`, but those of the arguments inlined from outside.
    fn collect_classes(&self, t: TNodeId, out: &mut Vec<SymbolId>) {
        match *self.tpd.tree(t) {
            T::Inlined { call: None, .. } => return,
            T::TypeDef { .. } => {
                if let Some(c) = self.tpd.sym(t).filter(|&c| self.u.symbol(c).kind == Kind::Class) {
                    out.push(c);
                }
            }
            _ => {}
        }
        self.tpd.children(t).into_iter().for_each(|c| self.collect_classes(c, out));
    }
}
