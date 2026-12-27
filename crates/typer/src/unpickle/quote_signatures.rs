// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//! The signatures the members of a quote's local classes were pickled with, before its types are
//! spliced.

use super::Unpickler;
use crate::defn::type_ref;
use crate::signatures::{info_params_sig, params_sig};
use rustc_hash::FxHashSet;
use tasty::{Kind, Symbol, SymbolId, Type, TypeId, Universe};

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
    /// as in dotty's unpickling before `spliceTypes`, also in the bounds of the type parameters and
    /// type members of the quote (`T <: V`).
    pub fn pickled_params_sig(&mut self, s: SymbolId) -> Vec<String> {
        let info = self.u.info(s);
        let pickled = self.before_splicing(info);
        match pickled == info {
            true => params_sig(self.u, s),
            false => info_params_sig(self.u, pickled),
        }
    }

    /// `t` before the types of the quote read are spliced.
    fn before_splicing(&mut self, t: TypeId) -> TypeId {
        if self.pickled_holes.is_empty() {
            return t;
        }
        for s in self.type_symbols(t) {
            self.record_bounded_by_hole(s);
        }
        let holes = &self.pickled_holes;
        self.u.map_type(t, &mut |u, part| {
            let r = referenced(u, part)?;
            holes.iter().find(|&&(x, _)| x == r).map(|&(_, t)| t)
        })
    }

    /// Records an abstract type standing for type parameter or type member `s` of the quote read,
    /// if its bounds or alias refer to a spliced type, with those before splicing.
    fn record_bounded_by_hole(&mut self, s: SymbolId) {
        let recorded = |p: &Self, s| p.pickled_holes.iter().any(|&(x, _)| x == s);
        let (mut seen, mut todo) = (FxHashSet::default(), vec![s]);
        let mut spliced = false;
        while let Some(r) = todo.pop().filter(|_| !spliced) {
            spliced = recorded(self, r);
            if !spliced && seen.insert(r) {
                let info = self.u.info(r);
                todo.extend(self.type_symbols(info));
            }
        }
        if !spliced || recorded(self, s) {
            return;
        }

        let symbol = Symbol { decls: Vec::new(), tree: None, ..self.u.symbol(s).clone() };
        let abstracted = self.u.define(symbol);
        self.u.unenter(abstracted);
        let reference = type_ref(self.u, abstracted);
        self.pickled_holes.push((s, reference));
        let info = self.u.info(s);
        let info = self.before_splicing(info);
        self.u.set_info(abstracted, info);
    }

    /// The type parameters, type members and spliced types of the quote read among the parts of `t`.
    fn type_symbols(&mut self, t: TypeId) -> Vec<SymbolId> {
        let mut found = Vec::new();
        self.u.any_part_mut(t, &mut |u, part| {
            found.extend(referenced(u, part).filter(|&s| {
                let s = u.symbol(s);
                matches!(s.kind, Kind::Type | Kind::TypeParam) && s.tree.is_some_and(|(f, _)| f == self.file)
            }));
            false
        });
        found
    }
}

/// Determines the symbol `t` refers to, also as the type parameter or member `C.this.T` of a class.
fn referenced(u: &mut Universe, t: TypeId) -> Option<SymbolId> {
    match *u.ty(t) {
        Type::TypeRef(prefix, _) if u.this_of(prefix).is_some() => u.resolve_ref(t),
        _ => u.sym_of(t),
    }
}
