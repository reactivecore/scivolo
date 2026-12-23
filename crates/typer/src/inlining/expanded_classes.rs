//! The classes an inline expansion defines, checked as dotty's phases after the typer check them.

use super::Inlining;
use crate::tpd::{TNodeId, Tree as T};
use rustc_hash::FxHashSet;
use tasty::Kind;

impl Inlining<'_> {
    /// Reports the members of each class that expansion `r` of the outermost inline call defines,
    /// those of nested inline calls and macro results included, that clash after erasure (E120)
    /// at that call, as dotty's `ElimErasedValueType` does for a local class of an inline method
    /// or a quote whose members mention its type parameter, once it is bound
    /// (scala/scala3#25245). Only the trees made from tree index `made_from` on are searched, each
    /// once, so that the arguments and the expansions checked before are not.
    pub fn check_expanded_classes(&mut self, r: TNodeId, made_from: usize) {
        let mut classes = Vec::new();
        let mut seen = FxHashSet::default();
        let mut pending = vec![r];
        while let Some(t) = pending.pop() {
            if t.index() < made_from || !seen.insert(t) {
                continue;
            }
            match *self.tpd.tree(t) {
                T::Inlined { call: None, .. } => continue,
                T::TypeDef { .. } => {
                    classes.extend(self.tpd.sym(t).filter(|&c| self.u.symbol(c).kind == Kind::Class))
                }
                _ => {}
            }
            pending.extend(self.tpd.children(t));
        }
        if !classes.is_empty() {
            let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
            self.host.check_expanded_classes(lent, &classes, self.outermost_span);
        }
    }
}
