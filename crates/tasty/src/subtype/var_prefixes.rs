// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Members selected by name on a type variable of the constraint.

use super::Cmp;
use crate::SymbolId;
use crate::types::{Type, TypeId};

impl Cmp<'_> {
    /// Looks up the member named type `t` selects on a type variable in the variable's instance,
    /// else in its upper bound, as `?D.BinaryStream` of a dependent result read from TASTy whose
    /// parameter a variable approximates (dotty's `TypeVar.underlying`); `None` for another prefix.
    pub fn var_member(&mut self, t: TypeId) -> Option<SymbolId> {
        let (Type::TypeRef(prefix, name) | Type::TermRef(prefix, name)) = *self.u.ty(t) else { return None };
        let v = self.u.var(prefix)?;
        let site = self.vars.instance(v).unwrap_or_else(|| self.vars.bounds(v).1);
        let selected = match *self.u.ty(t) {
            Type::TypeRef(..) => Type::TypeRef(site, name),
            _ => Type::TermRef(site, name),
        };
        let selected = self.u.intern_type(selected);
        self.u.resolve_ref(selected)
    }
}
