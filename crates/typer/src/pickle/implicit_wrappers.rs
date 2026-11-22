// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/Desugar.scala
//! The parameters an implicit class's conversion method shares with the class's constructor.

use super::TreePickler;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use tasty::tags::IMPLICIT;
use tasty::{Kind, SymbolId, Type};

impl TreePickler<'_> {
    /// Shares the type trees of the value parameters `clauses` of method `m`, if it is an
    /// implicit class's conversion method, with those of the class's primary constructor: one
    /// tree in dotty's `desugar.classDef`, typed once (`Namer.typedAheadType`).
    pub fn share_wrapper_params(&mut self, m: SymbolId, clauses: &[Vec<TNodeId>]) {
        let Some(ctor) = self.wrapped_constructor(m) else { return };
        let ctor_params = self.value_params(ctor);
        let params: Vec<TNodeId> = (clauses.iter().flatten())
            .filter_map(|&p| match *self.tpd.tree(p) {
                T::ValDef { tpt, .. } => Some(tpt),
                _ => None,
            })
            .collect();
        if params.len() != ctor_params.len() {
            return;
        }
        for (tpt, ctor_param) in params.into_iter().zip(ctor_params) {
            let Some(&first) = self.param_tpts.get(&ctor_param) else { continue };
            self.share_same_types(first, tpt);
        }
    }

    /// Shares type tree `copy` with `first`, two typings of one tree, where it has the same span
    /// and type, else its children with `first`'s: the parts that name the method's own type
    /// parameters are its own.
    fn share_same_types(&mut self, first: TNodeId, copy: TNodeId) {
        if self.tpd.span(first) != self.tpd.span(copy) {
            return;
        }
        if self.tpd.get(first).tpe == self.tpd.get(copy).tpe {
            return self.share_unhealed(first, copy);
        }
        let (a, b) = (self.tpd.children(first), self.tpd.children(copy));
        if a.len() == b.len() {
            for (f, c) in a.into_iter().zip(b) {
                self.share_same_types(f, c);
            }
        }
    }

    /// The primary constructor of the implicit class whose conversion method is `m`, if it is
    /// one: an implicit method beside an implicit class of its name, returning the class.
    pub fn wrapped_constructor(&mut self, m: SymbolId) -> Option<SymbolId> {
        let sym = self.u.symbol(m);
        if sym.kind != Kind::Def || !sym.flags.has(IMPLICIT) {
            return None;
        }
        let (owner, name) = (sym.owner?, sym.name.clone());
        let info = self.u.info(m);
        let result = self.u.result_type(info);
        let class = self.u.class_symbol(result)?;
        let c = self.u.symbol(class);
        if c.owner != Some(owner) || c.name != name || !c.flags.has(IMPLICIT) {
            return None;
        }
        self.u.decls_named(class, nme::CONSTRUCTOR).first().copied()
    }

    /// The value parameters of method `m` pickled before, in order.
    fn value_params(&mut self, m: SymbolId) -> Vec<SymbolId> {
        let mut t = self.u.info(m);
        let mut out = Vec::new();
        loop {
            match *self.u.ty(t) {
                Type::Poly { result, .. } => t = result,
                Type::Method { binder, result, .. } => {
                    out.extend(self.method_binders.get(&binder).into_iter().flatten().copied());
                    t = result;
                }
                _ => return out,
            }
        }
    }
}
