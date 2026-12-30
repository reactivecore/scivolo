// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Arguments that are methods not applied yet, as typed before their adaptation.

use super::super::Typer;
use crate::tpd::TNodeId;
use tasty::{Type, TypeId};

impl Typer<'_> {
    /// Tells whether `tree` is a method or polymorphic method not applied yet, as `sym.name` of a
    /// `def name(using Context): Name` before its adaptation applies it.
    pub fn is_method_typed(&mut self, tree: TNodeId) -> bool {
        let tpe = self.zonk(self.tpd.tpe(tree));
        let info = self.method_info(tpe).unwrap_or(tpe);
        matches!(self.u.ty(info), Type::Method { .. } | Type::Poly { .. })
    }

    /// Tells whether `tree` is a method not applied yet whose first clause is an implicit one.
    pub fn takes_implicits_first(&mut self, tree: TNodeId) -> bool {
        let tpe = self.zonk(self.tpd.tpe(tree));
        let info = self.method_info(tpe).unwrap_or(tpe);
        let info = self.u.strip_poly(info);
        self.u.method(info).is_some_and(|m| m.implicit)
    }

    /// Tells whether `tree` is a method not applied yet, as `is_method_typed`, but not one of a
    /// single empty parameter list, as the Java method `s.length` that adaptation applies to `()`.
    pub fn is_method_with_params_typed(&mut self, tree: TNodeId) -> bool {
        let tpe = self.zonk(self.tpd.tpe(tree));
        self.empty_method_result(tpe).is_none() && self.is_method_typed(tree)
    }

    /// Gives the result type of `tpe` if it is a method of a single empty parameter list, the
    /// type of a reference to it applied to `()`.
    pub fn empty_method_result(&mut self, tpe: TypeId) -> Option<TypeId> {
        let info = self.method_info(tpe).unwrap_or(tpe);
        let m = self.u.method(info).filter(|m| m.params.is_empty() && !m.implicit && !m.contextual)?;
        let result = m.result;
        self.u.method(result).is_none().then_some(result)
    }
}
