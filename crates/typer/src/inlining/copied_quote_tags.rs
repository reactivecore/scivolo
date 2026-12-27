//! The tags of a copied quote and the givens of a copied quote pattern's type variables.

use super::Inlining;
use crate::tpd::{TNodeId, TreeTypeMap, tagged_type};
use tasty::{SymbolId, TypeId};

impl Inlining<'_> {
    /// Gives `copy`, made from `t` with map `m`, the tags of `t` if it is a quote, their types and
    /// paths mapped by `m`; a tag whose path is no longer a reference to a term is dropped, as is
    /// that of a type parameter `T` the call gives a type that needs none, as `Int`.
    /// `heal_quotes` heals them at the outermost call once its expansion is complete.
    pub fn copy_quote_tags(&mut self, m: &TreeTypeMap, t: TNodeId, copy: TNodeId) {
        let tags = self.tpd.quote_tags(t).to_vec();
        if tags.is_empty() {
            return;
        }
        let mut mapped = Vec::new();
        for (tpe, path) in tags {
            let (tpe, path) = (self.map_type(m, tpe), self.map_type(m, path));
            if self.is_abstract_ref(tpe)
                && self.u.sym_of(path).is_some_and(|s| self.u.symbol(s).kind.is_term())
            {
                mapped.push((tpe, path));
            }
        }
        if !mapped.is_empty() {
            self.tpd.set_quote_tags(copy, mapped);
        }
    }

    /// Whether `t` refers to an abstract type or type parameter, not to an alias.
    fn is_abstract_ref(&mut self, t: TypeId) -> bool {
        let tagged = tagged_type(self.u, t).is_some_and(|t| !self.u.is_class(t.sym));
        tagged && self.u.quoted_alias(t).is_none()
    }

    /// Records for the copy of each quote pattern type variable among pattern variables `vars`
    /// the copy of its given `Type[t]`, both renamed by `m`.
    pub fn copy_pattern_givens(&mut self, m: &TreeTypeMap, vars: &[SymbolId]) {
        for &v in vars {
            let Some(given) = self.tpd.pattern_given(v) else { continue };
            if let (Some(&v), Some(&given)) = (m.syms.get(&v), m.syms.get(&given)) {
                self.tpd.set_pattern_given(v, given);
            }
        }
    }
}
