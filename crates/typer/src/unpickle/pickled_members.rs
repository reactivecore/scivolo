// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/TreeTypeMap.scala
//   compiler/src/dotty/tools/dotc/core/Symbols.scala
//! The types the members of a quote's local classes keep from the quote's pickle.

use super::Unpickler;
use crate::tpd::{TNodeId, Tree as T};
use tasty::{Kind, SymbolId};

impl Unpickler<'_> {
    /// Records, for lowering, the pickled type (`pickled`) of each member of a local class of the
    /// quote read at `root`, of each parameter of such a method and of each type member, where it
    /// mentions a spliced type and dotty's `spliceTypes` keeps the member: the class is not copied,
    /// as no definition of its block mentions a spliced type in its type or, for a class, its
    /// parents (dotty's `mapSymbols`), and no enclosing definition is copied. So `f(a: V)` of
    /// `class Box { def f(a: V) }` erases to `f(Object)` while `V` is `(Int, String)`.
    pub fn record_pickled_members(&mut self, root: TNodeId) {
        if !self.pickled_holes.is_empty() {
            self.keep_pickled(root, false);
        }
    }

    /// Records the pickled types of the members of the classes of `t` that `copied` (an enclosing
    /// definition is copied) does not rule out.
    fn keep_pickled(&mut self, t: TNodeId, copied: bool) {
        let mut copied = copied;
        match *self.tpd.tree(t) {
            T::Block { stats, .. } if !copied => {
                let defs: Vec<SymbolId> = (self.tpd.items(stats).iter())
                    .filter(|&&s| {
                        matches!(self.tpd.tree(s), T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. })
                    })
                    .filter_map(|&s| self.tpd.sym(s))
                    .collect();
                copied = defs.into_iter().any(|d| self.changes(d));
            }
            T::Template { constr, body, .. } if !copied => {
                let members = std::iter::once(constr).chain(self.tpd.items(body).iter().copied());
                for m in members.collect::<Vec<_>>() {
                    self.keep_member(m);
                }
            }
            _ => {}
        }
        for c in self.tpd.children(t) {
            self.keep_pickled(c, copied);
        }
    }

    /// Records the pickled types of class member `m`, if a definition, and of its parameters.
    fn keep_member(&mut self, m: TNodeId) {
        let params = match *self.tpd.tree(m) {
            T::DefDef { paramss, .. } => self.tpd.clause_items(paramss).to_vec(),
            T::ValDef { .. } | T::TypeDef { .. } => Vec::new(),
            _ => return,
        };
        let params = params.into_iter().flat_map(|l| self.tpd.items(l).to_vec());
        let defs = std::iter::once(m).chain(params).filter_map(|d| self.tpd.sym(d)).collect::<Vec<_>>();
        for s in defs {
            if self.u.symbol(s).kind == Kind::Class {
                continue;
            }
            let info = self.u.info(s);
            let pickled = self.pickled(info);
            if pickled != info {
                self.u.set_pickled_info(s, pickled);
            }
        }
    }

    /// Whether local definition `s` mentions a spliced type: in its parents for a class, else in
    /// its type (dotty's `ReplaceSplicedTyped`).
    fn changes(&mut self, s: SymbolId) -> bool {
        let types = match self.u.symbol(s).kind {
            Kind::Class => self.u.parents(s),
            _ => vec![self.u.info(s)],
        };
        types.into_iter().any(|t| self.pickled(t) != t)
    }
}
