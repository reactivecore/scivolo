// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/Inliner.scala
//! Members selected on the stand-in (skolem) of an argument in the type of a transparent inline call.

use super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use tasty::{Type, TypeId};

impl Typer<'_> {
    /// Finds the member of an argument that expansion `t` of `call` selects, as `s.get` for `ig(x)`,
    /// `def x: W[Int]` and `inline def ig(s: S): s.St = s.get`, whose type the call has and
    /// which stands for another; one that is only bounded is replaced by its bound where the argument
    /// goes out of scope.
    pub fn argument_member(&mut self, call: TNodeId, t: TNodeId) -> Option<TypeId> {
        let called = self.tpd.tpe(call);
        if self.u.has_var(called) || self.selected_on_skolems(called).is_empty() {
            return None;
        }
        let mut e = t;
        while let T::Inlined { expansion: inner, .. } | T::Block { expr: inner, .. } = *self.tpd.tree(e) {
            e = inner;
        }
        let T::Select { .. } = *self.tpd.tree(e) else { return None };
        let member = self.tpd.sym(e)?;

        let (Type::Sym(Some(value), _) | Type::TypeRef(value, _)) = *self.u.ty(called) else { return None };
        let reference = self.u.intern_type(Type::Sym(Some(value), member));
        let selected = self.u.widen(reference);
        let alias = self.u.dealias(called);
        (alias != called && self.u.dealias(selected) == alias).then_some(reference)
    }

    /// Lists the members in `t` selected on a stand-in of an argument, each with the argument's type.
    pub fn selected_on_skolems(&self, t: TypeId) -> Vec<(TypeId, TypeId)> {
        let mut members = Vec::new();
        self.u.for_each_part(t, &mut |u, part| {
            if let Type::TypeRef(prefix, _) | Type::Sym(Some(prefix), _) = *u.ty(part)
                && let Type::Skolem(_, value) = *u.ty(prefix)
            {
                members.push((part, value));
            }
        });
        members
    }
}
