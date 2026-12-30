// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Members selected on a type variable of the constraint.

use super::Cmp;
use crate::types::{MAX_STEPS, Type, TypeId, VarId};
use crate::{Kind, SymbolId, Universe};

impl Universe {
    /// Selects the member of `prefix` with the name and kind of `s`, as `c.in` for `in` of `trait A
    /// { val in: A }` and `object c extends A { val in: A { type T = Int } }`; `s` if there is none.
    pub fn reselected(&mut self, prefix: TypeId, s: SymbolId) -> SymbolId {
        if self.symbol(s).kind == Kind::Val {
            return self.member_on_prefix(prefix, s);
        }
        let (name, kind) = (self.symbol(s).name.clone(), self.symbol(s).kind);
        let members = self.member_of_type(prefix, &name);
        members.into_iter().find(|&m| self.symbol(m).kind == kind).unwrap_or(s)
    }
}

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
    /// `?S := streams.type` and `object streams extends Streams { type B = String }`; also of a
    /// path that starts with the variable, as `?A.in.T` for `?A := c.type` (dotty's reload of a
    /// `NamedType` with a provisional prefix).
    pub fn on_instance(&mut self, prefix: Option<TypeId>, s: SymbolId) -> (Option<TypeId>, SymbolId) {
        let mut on = (prefix, s);
        while let Some(settled) = on.0.and_then(|p| self.settled_path(p)) {
            on = (Some(settled), self.u.reselected(settled, on.1));
        }
        match on.0 {
            Some(p) if matches!(self.u.ty(p), Type::Or(..)) => (Some(self.with_instances(p)), on.1),
            _ => on,
        }
    }

    /// Replaces the type variables in `t` that have instances by them, also in those.
    fn with_instances(&mut self, mut t: TypeId) -> TypeId {
        let vars = &*self.vars;
        for _ in 0..MAX_STEPS {
            if !self.u.has_var(t) {
                break;
            }
            let next = self.u.map_type(t, &mut |u, part| u.var(part).and_then(|v| vars.instance(v)));
            if next == t {
                break;
            }
            t = next;
        }
        t
    }

    /// The instance of type variable `prefix`, or the path `prefix` with the variable it starts
    /// with replaced by its instance; `None` if there is none.
    pub fn settled_path(&mut self, prefix: TypeId) -> Option<TypeId> {
        match *self.u.ty(prefix) {
            Type::Var(v) => self.vars.instance(v),
            Type::Sym(Some(p), s) => {
                let p = self.settled_path(p)?;
                let s = self.u.reselected(p, s);
                Some(self.u.intern_type(Type::Sym(Some(p), s)))
            }
            _ => None,
        }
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

    /// Tells whether `t` is a type variable that stands for a value, as the one of parameter `x` of
    /// a dependent result `x.T` (dotty's `isStable` of its upper bound `X & Singleton`).
    pub fn is_singleton_var(&mut self, t: TypeId) -> bool {
        let singleton = self.u.defn().singleton;
        let Some(v) = self.u.var(t) else { return false };
        let hi = self.vars.bounds(v).1;
        self.u.operands(hi, false).into_iter().any(|p| self.u.sym_of(p) == Some(singleton))
    }
}
