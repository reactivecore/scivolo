// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Members selected on a type variable of the constraint.

use super::Cmp;
use crate::SymbolId;
use crate::types::{Type, TypeId, VarId};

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

    /// Selects member `s` of type variable `prefix` on the variable's instance, if it has one: the
    /// member of its name there, as `streams.B`, an alias of `String`, for `?S.B` with
    /// `?S := streams.type` and `object streams extends Streams { type B = String }` (dotty's
    /// reload of a `NamedType` with a provisional prefix).
    pub fn on_instance(&mut self, prefix: Option<TypeId>, s: SymbolId) -> (Option<TypeId>, SymbolId) {
        let mut on = (prefix, s);
        while let Some(v) = on.0.and_then(|p| self.u.var(p))
            && let Some(instance) = self.vars.instance(v)
        {
            let (name, kind) = (self.u.symbol(on.1).name.clone(), self.u.symbol(on.1).kind);
            let members = self.u.member_of_type(instance, &name);
            let member = members.into_iter().find(|&m| self.u.symbol(m).kind == kind);
            on = (Some(instance), member.unwrap_or(on.1));
        }
        on
    }

    /// Determines the instance of type variable `v`: of a type member selected on another variable,
    /// as `?P.St`, what the refinement of that one's instance makes it an alias of, as `Int` for
    /// `?P := (x : S { type St = Int })` (dotty's `replace` of `?P` in the constraint, a
    /// `derivedSelect`).
    pub fn settled_instance(&mut self, v: VarId) -> Option<TypeId> {
        let instance = self.vars.instance(v)?;
        let Type::Sym(Some(prefix), member) = *self.u.ty(instance) else { return Some(instance) };
        let on = self.u.var(prefix).and_then(|p| self.vars.instance(p));
        let Some(on) = on.filter(|&t| matches!(self.u.ty(t), Type::Skolem(..) | Type::Refined(..))) else {
            return Some(instance);
        };
        let info = self.u.refinement_info(on, member);
        Some(info.and_then(|i| self.u.type_alias(i)).unwrap_or(instance))
    }
}
