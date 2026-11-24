// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/NamerOps.scala
//! The type parameters of a secondary constructor, inside its body equal to those of its class
//! (dotty's `linkConstructorParams`).

use super::Typer;
use names::nme;
use syntax::ast::{NodeId, Tree};
use tasty::{SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Bounds each type parameter of secondary constructor `sym`, defined by `def`, by the type
    /// parameter of its class at the same position from both sides; the infos replaced.
    pub fn link_constructor_params(&mut self, sym: SymbolId, def: NodeId) -> Vec<(SymbolId, TypeId)> {
        let Some(class) = self.u.symbol(sym).owner else { return Vec::new() };
        if self.u.symbol(sym).name != nme::CONSTRUCTOR || self.syms.primary_ctors.get(&class) == Some(&sym) {
            return Vec::new();
        }
        let Some(first) = self.def_clauses(def).into_iter().next() else { return Vec::new() };
        let own: Vec<SymbolId> = first
            .iter()
            .filter(|&&p| matches!(self.ast.tree(p), Tree::TypeDef { .. }))
            .filter_map(|p| self.syms.by_tree.get(p).copied())
            .collect();
        let class_params = self.u.type_params(class);
        if own.len() != class_params.len() {
            return Vec::new();
        }
        for ctor in self.u.decls_named(class, nme::CONSTRUCTOR) {
            self.complete(ctor);
        }
        let class_ref = self.u.intern_type(Type::Sym(None, class));
        let this = self.u.intern_type(Type::This(class_ref));
        own.into_iter()
            .zip(class_params)
            .map(|(p, c)| {
                let saved = self.u.info(p);
                let linked = self.u.intern_type(Type::Sym(Some(this), c));
                let bounds = self.u.intern_type(Type::Bounds(linked, linked));
                self.u.set_info(p, bounds);
                (p, saved)
            })
            .collect()
    }

    /// Replaces in `tpe` each type parameter of a secondary constructor linked to its class's by
    /// that one, as dotty's GADT constraint unifies the two.
    pub fn with_class_params(&mut self, tpe: TypeId) -> TypeId {
        self.u.map_type(tpe, &mut |u, x| {
            let (None, s) = u.sym_ref(x)? else { return None };
            let owner = u.symbol(s).owner?;
            if u.symbol(owner).name != nme::CONSTRUCTOR {
                return None;
            }
            let info = u.info(s);
            let (lo, hi) = u.bounds(info)?;
            let class = u.symbol(owner).owner?;
            match *u.ty(lo) {
                Type::Sym(Some(this), c) if lo == hi && matches!(*u.ty(this), Type::This(_)) => {
                    u.type_params(class).contains(&c).then_some(lo)
                }
                _ => None,
            }
        })
    }

    /// Restores the infos `link_constructor_params` replaced.
    pub fn unlink_constructor_params(&mut self, saved: Vec<(SymbolId, TypeId)>) {
        for (p, info) in saved {
            self.u.set_info(p, info);
        }
    }
}
