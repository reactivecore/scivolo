// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/quoted/PickledQuotes.scala
//! The types of a quote around a filled hole.

use crate::host::Host;
use tasty::{Type, TypeId};
use typer::tpd::{TNodeId, Tree as T};

impl Host {
    /// Gives `placeholder` in the quote tree `t` the type `tpe` of the tree filling it, and
    /// retypes the selections, applications but of constructors, blocks and inlined trees around
    /// it from their children (dotty's `spliceTerms`, whose `cpy` retypes the trees around a
    /// hole); whether `t` holds the placeholder.
    pub fn retype_around(&mut self, t: TNodeId, placeholder: TNodeId, tpe: TypeId) -> bool {
        if t == placeholder {
            self.tpd.get_mut(t).tpe = Some(tpe);
            return true;
        }
        let kids = self.tpd.children(t).to_vec();
        let holds = kids.into_iter().fold(false, |holds, c| self.retype_around(c, placeholder, tpe) | holds);
        if holds && let Some(retyped) = self.retyped(t) {
            self.tpd.get_mut(t).tpe = Some(retyped);
        }
        holds
    }

    /// The type of node `t` from the types of its children, `None` to keep its own.
    fn retyped(&mut self, t: TNodeId) -> Option<TypeId> {
        match *self.tpd.tree(t) {
            T::Select { qualifier, .. } => {
                let m = self.tpd.sym(t)?;
                let prefix = self.tpd.get(qualifier).tpe?;
                Some(self.u.intern_type(Type::Sym(Some(prefix), m)))
            }
            T::Apply { fun, args } => {
                let meth = self.tpd.sym(self.tpd.meth_part(fun));
                if meth.is_some_and(|m| self.u.is_constructor(m)) {
                    return None;
                }
                let args = self.tpd.items(args).to_vec();
                self.reflect().apply_type(fun, &args).ok()
            }
            T::TypeApply { fun, args } => {
                let args = self.tpd.items(args).to_vec();
                self.reflect().type_apply_type(fun, &args).ok()
            }
            T::Inlined { expansion, .. } => self.tpd.get(expansion).tpe,
            T::Block { stats, expr } => {
                let locals: Vec<_> = self.tpd.items(stats).iter().filter_map(|&s| self.tpd.sym(s)).collect();
                let tpe = self.tpd.get(expr).tpe?;
                let mut local = false;
                self.u.map_type(tpe, &mut |u, part| {
                    local |= u.sym_of(part).is_some_and(|s| locals.contains(&s));
                    None
                });
                (!local).then_some(tpe)
            }
            _ => None,
        }
    }
}
