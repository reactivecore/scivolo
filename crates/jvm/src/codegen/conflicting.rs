// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/jvm/BCodeHelpers.scala
//! The names of a companion class that keep static forwarders out (dotty's `conflictingNames`).

use super::{Gen, method_name};
use std::collections::HashSet;
use tasty::PRIMITIVE_VALUE_CLASSES;
use tasty::SymbolId;
use tasty::tags::{INLINE, PRIVATE};

impl Gen<'_, '_> {
    /// Collects the names of the term members of erased class `c`: its own and the non-private
    /// ones of its base classes, but those erasure drops (inline and erased members).
    pub fn conflicting_names(&mut self, c: SymbolId) -> HashSet<String> {
        let primitive = PRIMITIVE_VALUE_CLASSES.contains(&self.l.u.full_name(c).as_str());
        let bases = if primitive { vec![c] } else { self.l.u.linearization(c) };
        let mut names = HashSet::new();
        for b in bases {
            for m in self.l.u.decls(b).unwrap_or_default() {
                let s = self.l.u.symbol(m);
                let inherited_private = b != c && s.flags.has(PRIVATE);
                if s.kind.is_term() && !inherited_private && !self.is_effectively_erased(m) {
                    names.insert(method_name(self.l.u, m));
                }
            }
        }
        names
    }

    /// Whether erasure drops member `m`: an erased member, a deferred inline one, or an inline one
    /// that overrides no member that is not inline (dotty's `isEffectivelyErased`).
    fn is_effectively_erased(&mut self, m: SymbolId) -> bool {
        if lower::is_erased(self.l.u, m) {
            return true;
        }
        let s = self.l.u.symbol(m);
        let Some(owner) = s.owner.filter(|_| s.flags.has(INLINE)) else { return false };
        if lower::backend::forwarders::is_deferred(self.l, m) {
            return true;
        }
        let s = self.l.u.symbol(m);
        let name = s.name.clone();
        let site = self.l.u.this_type(owner);
        let bases = self.l.u.linearization(owner);
        !bases.into_iter().skip(1).any(|b| {
            self.l.u.decls_named(b, &name).into_iter().any(|o| {
                let other = self.l.u.symbol(o);
                other.kind.is_term() && !other.flags.has(INLINE) && self.l.u.info_matches(site, m, o)
            })
        })
    }
}
