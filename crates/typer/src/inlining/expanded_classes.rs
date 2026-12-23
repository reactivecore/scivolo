//! The classes a macro's result defines, checked as dotty's phases after the typer check them.

use super::Inlining;
use crate::tpd::{Mark, TNodeId, Tree as T};
use tasty::tags::INLINE;
use tasty::{Kind, SymbolId};

impl Inlining<'_> {
    /// Marks retyped macro result `r` as spliced in the call's source if `made_in_call`; reports
    /// the members of each class `r` defines that clash after erasure (E120) at the outermost
    /// call, as dotty's `ElimErasedValueType` does for a quoted local class whose members' types
    /// mention a spliced type (scala/scala3#25245).
    pub fn spliced_result(&mut self, r: TNodeId, made_in_call: bool) -> TNodeId {
        if made_in_call {
            self.tpd.mark(r, Mark::SplicedInCall);
        }

        let mut classes = Vec::new();
        self.collect_classes(r, &mut classes);
        if !classes.is_empty() {
            let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
            self.host.check_expanded_classes(lent, &classes, self.outermost_span);
        }
        r
    }

    /// Adds the classes defined in `t` to `out`, but those of the inline calls expanded in it.
    fn collect_classes(&self, t: TNodeId, out: &mut Vec<SymbolId>) {
        match *self.tpd.tree(t) {
            T::Inlined { call: Some(call), .. } if self.is_inline_call(call) => return,
            T::TypeDef { .. } => {
                if let Some(c) = self.tpd.sym(t).filter(|&c| self.u.symbol(c).kind == Kind::Class) {
                    out.push(c);
                }
            }
            _ => {}
        }
        self.tpd.children(t).into_iter().for_each(|c| self.collect_classes(c, out));
    }

    fn is_inline_call(&self, call: TNodeId) -> bool {
        let meth = self.tpd.sym(self.tpd.meth_part(call));
        meth.is_some_and(|m| self.u.symbol(m).kind == Kind::Def && self.u.symbol(m).flags.has(INLINE))
    }
}
