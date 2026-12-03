// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/TypeAssigner.scala

use super::Typer;
use crate::tpd::TNodeId;
use names::nme;
use tasty::{SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Reports `apply` or `update` of `Array` in selection `select` on `this` of a class with an
    /// array self type, as `self(0)` in `class Foo[U] { self: Array[U] => ... }`, whose erased
    /// qualifier is the class and not an array (dotty's `arrayElemType` in
    /// `TypeAssigner.selectionType` after erasure).
    pub fn check_array_select(&mut self, select: TNodeId, qual_tpe: TypeId, sym: SymbolId) {
        let name = self.u.symbol(sym).name.as_str();
        if name != nme::APPLY && name != nme::UPDATE {
            return;
        }
        let array = self.defn.array(self.u).ok();
        if self.u.symbol(sym).owner != array {
            return;
        }
        let Type::This(cls) = *self.u.ty(qual_tpe) else { return };
        let Some(c) = self.u.class_symbol(cls).filter(|&c| Some(c) != array) else { return };

        let erased = crate::defn::type_ref(self.u, c);
        let shown = self.u.show_user(erased);
        let span = self.tpd.span(select);
        let msg = format!("Expected Array but was {shown}");
        self.erasure_diags.error_at(span.start(), span.end(), span.point(), msg);
    }
}
