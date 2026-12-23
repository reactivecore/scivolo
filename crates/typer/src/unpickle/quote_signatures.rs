// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//! The signatures the members of a quote's local classes were pickled with, before its types are
//! spliced.

use super::Unpickler;
use crate::defn::type_ref;
use crate::signatures::{info_params_sig, params_sig};
use tasty::{SymbolId, Type, TypeId};

impl Unpickler<'_> {
    /// Records that spliced type symbol `sym`, defined by `def`, stands for an abstract type bounded
    /// by `pickled`, the type of its hole, in the signatures of the quote read.
    pub fn record_pickled_hole(&mut self, sym: SymbolId, def: tasty::NodeId, pickled: TypeId) {
        let bounds = self.u.intern_type(Type::Bounds(tasty::NOTHING, pickled));
        let abstracted = self.spliced_type_symbol(def, bounds);
        self.u.enter_tree_alias((self.file, def), sym);
        let abstracted = type_ref(self.u, abstracted);
        self.pickled_holes.push((sym, abstracted));
    }

    /// Determines the parameter part of the signature method `s` was pickled with: the spliced
    /// type symbols of the quote read stand for abstract types bounded by the types of their holes,
    /// as in dotty's unpickling before `spliceTypes`.
    pub fn pickled_params_sig(&mut self, s: SymbolId) -> Vec<String> {
        let info = self.u.info(s);
        let pickled = self.pickled(info);
        match pickled == info {
            true => params_sig(self.u, s),
            false => info_params_sig(self.u, pickled),
        }
    }

    /// Determines type `t` as the quote read was pickled: its spliced type symbols the abstract
    /// types bounded by the types of their holes.
    pub fn pickled(&mut self, t: TypeId) -> TypeId {
        let holes = &self.pickled_holes;
        self.u.map_type(t, &mut |u, part| match u.sym_ref(part) {
            Some((None, r)) => holes.iter().find(|&&(x, _)| x == r).map(|&(_, t)| t),
            _ => None,
        })
    }
}
