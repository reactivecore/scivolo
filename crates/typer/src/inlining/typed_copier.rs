// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//   compiler/src/dotty/tools/dotc/typer/TypeAssigner.scala
//! The types of copied selections and `Inlined` trees whose parts' types changed (dotty's
//! `TypedTreeCopier`).

use super::Inlining;
use crate::tpd::{TNodeId, Tree as T};
use crate::typer::stability::is_stable_member;
use tasty::{NOTHING, SymbolId, Type, TypeId};

impl Inlining<'_> {
    /// Retypes `copy`, a copy of `orig` whose children are copied, as dotty's `TypedTreeCopier`
    /// does when a child's type changed: a selection as `derive_select`, an `Inlined` tree as its
    /// expansion, avoiding its bindings (`TypeAssigner.avoidingType`). Other trees keep theirs.
    pub fn retype_copy(&mut self, orig: TNodeId, copy: TNodeId) {
        match (self.tpd.tree(orig), self.tpd.tree(copy)) {
            (&T::Select { qualifier: old, .. }, &T::Select { qualifier: new, .. }) => {
                self.derive_select(old, new, copy)
            }
            (&T::Inlined { expansion: old, .. }, &T::Inlined { bindings, expansion: new, .. }) => {
                let (old, new) = (self.tpd.get(old).tpe, self.tpd.get(new).tpe);
                let Some(tpe) = new.filter(|&n| Some(n) != old) else { return };
                let locals: Vec<SymbolId> =
                    self.tpd.items(bindings).iter().filter_map(|&b| self.tpd.sym(b)).collect();
                let tpe = match locals.iter().any(|&l| self.mentions(tpe, l)) {
                    true => self.avoid(tpe, &locals),
                    false => Some(tpe),
                };
                if let Some(tpe) = tpe {
                    self.tpd.get_mut(copy).tpe = Some(tpe);
                }
            }
            _ => {}
        }
    }

    /// Retypes selection `copy`, whose qualifier `new` copies `old` with another type, as
    /// `$x.toString` once hole `$x` is filled with `42`: its reference selected on the new
    /// qualifier's type, widened if unstable, `42.toString` (dotty's `TypedTreeCopier.Select`).
    /// A selection on `Nothing` keeps its type.
    fn derive_select(&mut self, old: TNodeId, new: TNodeId, copy: TNodeId) {
        let (old, new) = (self.tpd.get(old).tpe, self.tpd.get(new).tpe);
        let (Some(new), Some(tpe)) = (new.filter(|&n| Some(n) != old), self.tpd.get(copy).tpe) else {
            return;
        };
        let prefix = self.widen_if_unstable(new);
        if prefix == NOTHING {
            return;
        }
        if let Some(derived) = self.derived_select(tpe, prefix) {
            self.tpd.get_mut(copy).tpe = Some(derived);
        }
    }

    /// Reference `tpe` selected on `prefix` (dotty's `NamedType.derivedSelect`): the argument
    /// `prefix` gives a class type parameter, the alias a refinement of `prefix` gives a type
    /// member, else the member on the new prefix; `None` for another type or the same prefix.
    fn derived_select(&mut self, tpe: TypeId, prefix: TypeId) -> Option<TypeId> {
        let (p, member, selected) = match *self.u.ty(tpe) {
            Type::Sym(Some(p), s) => {
                (p, Some(s), Type::Sym(Some(prefix), self.u.member_on_prefix(prefix, s)))
            }
            Type::TermRef(p, n) => (p, None, Type::TermRef(prefix, n)),
            Type::TypeRef(p, n) => (p, self.u.resolve_ref(tpe), Type::TypeRef(prefix, n)),
            _ => return None,
        };
        if p == prefix {
            return None;
        }

        if let Some(m) = member.filter(|&m| !self.u.symbol(m).kind.is_term()) {
            if let Some(arg) = self.u.arg_for_param(prefix, m) {
                return Some(arg);
            }
            let name = self.u.symbol(m).name.clone();
            if let Some(alias) = self.u.lookup_refined(prefix, &name) {
                return Some(alias);
            }
        }
        Some(self.u.intern_type(selected))
    }

    /// `t` widened while it is a by-name type or a reference to a term that is not stable
    /// (dotty's `widenIfUnstable`).
    pub fn widen_if_unstable(&mut self, t: TypeId) -> TypeId {
        if let Some(r) = self.u.by_name(t) {
            return self.widen_if_unstable(r);
        }
        match self.u.sym_ref(t) {
            Some((_, s)) if self.u.symbol(s).kind.is_term() && !is_stable_member(self.u, s) => {
                match self.u.widen(t) {
                    w if w == t => t,
                    w => self.widen_if_unstable(w),
                }
            }
            _ => t,
        }
    }
}
