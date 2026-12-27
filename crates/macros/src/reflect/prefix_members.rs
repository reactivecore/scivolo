// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala

use super::{Fallible, unsupported};
use crate::host::Host;
use tasty::tags::PRIVATE;
use tasty::{SymbolId, Type, TypeId};

impl Host {
    /// Determines the member that `Select(qual, s)` refers to on a receiver of type `prefix`
    /// (dotty's `NamedType.computeDenot`): the member of `prefix` named as `s`, of several the one
    /// that matches `s`, as `get` of `trait A` for the `get` a macro makes in a subclass of `A` and
    /// selects on an `A`. A constructor, a member of a static object, of no class or of the class whose
    /// `this` the receiver is stays `s`. Where the lookup gives no single member, `s` stays if the
    /// receiver's class has it, else the selection is refused.
    pub fn member_on_receiver(&mut self, prefix: TypeId, s: SymbolId) -> Fallible<SymbolId> {
        let Some(owner) = self.u.symbol(s).owner.filter(|&o| self.u.is_class(o)) else { return Ok(s) };
        let this = match *self.u.ty(prefix) {
            Type::This(c) => self.u.class_symbol(c),
            _ => None,
        };
        if this == Some(owner)
            || !self.u.symbol(s).kind.is_term()
            || self.u.is_constructor(s)
            || self.u.is_static_owner(owner)
        {
            return Ok(s);
        }

        let name = self.u.symbol(s).name.clone();
        let private = self.u.symbol(s).flags.has(PRIVATE);
        let mut found = self.denoted_terms(prefix, &name).unwrap_or_default();
        found.retain(|&m| private || !self.u.symbol(m).flags.has(PRIVATE));
        if found.len() > 1 && !found.contains(&s) {
            found.retain(|&m| self.same_member(prefix, s, m));
        }

        match found[..] {
            [m] => Ok(m),
            _ if self.has_base_class(prefix, owner) => Ok(s),
            _ => unsupported("a selection of a member that its receiver lacks"),
        }
    }

    /// Whether the class of type `t`, widened, derives from `base`.
    fn has_base_class(&mut self, t: TypeId, base: SymbolId) -> bool {
        let widened = self.u.widen(t);
        self.u.base_classes(widened).contains(&base)
    }
}
