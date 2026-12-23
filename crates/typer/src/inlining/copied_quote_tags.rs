// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/staging/HealType.scala
//! The tags of a copied quote and the givens of a copied quote pattern's type variables.

use super::Inlining;
use crate::tpd::{TNodeId, TaggedType, TreeTypeMap, tagged_type};
use tasty::{SymbolId, Type, TypeId};

impl Inlining<'_> {
    /// Gives `copy`, made from `t` with map `m`, the tags of `t` if it is a quote: for each abstract
    /// type (`tagged_type`) in a type of a tag of `t` mapped by `m`, the stable path a search for its
    /// `Type` finds at the outermost call (dotty's `tryHeal` after the inlining), its tag of `t`
    /// mapped where that search cannot run, else the given of the quote pattern binding it; a type
    /// without a path to its `Type` gets no tag, which the lowering refuses.
    pub fn copy_quote_tags(&mut self, m: &TreeTypeMap, t: TNodeId, copy: TNodeId) {
        let tags = self.tpd.quote_tags(t).to_vec();
        if tags.is_empty() {
            return;
        }
        let mut used: Vec<(TaggedType, TypeId)> = Vec::new();
        let mut copied = Vec::new();
        for (tpe, path) in tags {
            let (tpe, path) = (self.map_type(m, tpe), self.map_type(m, path));
            copied.push((tpe, path));
            self.u.any_part_mut(tpe, &mut |u, x| {
                if let Some(tagged) = tagged_type(u, x)
                    && !u.is_static_symbol(tagged.sym)
                    && u.alias_of(tagged.sym).is_none()
                    && !used.iter().any(|(t, _)| t.tpe == tagged.tpe)
                {
                    used.push((tagged, x));
                }
                false
            });
        }
        let mut mapped = Vec::new();
        for (tagged, x) in used {
            let evidence = match self.type_evidence(x) {
                Ok(found) => found,
                Err(()) => copied.iter().find(|&&(t, _)| t == tagged.tpe).map(|&(_, path)| path),
            };
            let path = match evidence.filter(|&p| self.is_term_path(p)) {
                Some(p) => Some(p),
                None => self.tpd.pattern_given(tagged.sym).map(|g| self.u.intern_type(Type::Sym(None, g))),
            };
            mapped.extend(path.map(|p| (tagged.tpe, p)));
        }
        if !mapped.is_empty() {
            self.tpd.set_quote_tags(copy, mapped);
        }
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

    /// The `Type[tpe]` a search at the outermost call finds, none if it finds none; `Err` where the
    /// search is refused or has no context of the call.
    fn type_evidence(&mut self, tpe: TypeId) -> Result<Option<TypeId>, ()> {
        let tycon = self.u.class_ref(tasty::defn::QUOTED_TYPE);
        let pt = self.u.intern_applied(tycon, &[tpe]);
        let found = self.summon(pt, self.outermost_span).map_err(|_| ())?;
        Ok(found.map(|f| self.tpd.tpe(f)))
    }

    /// Whether `path` is a reference to a term.
    fn is_term_path(&mut self, path: TypeId) -> bool {
        self.u.sym_of(path).is_some_and(|s| self.u.symbol(s).kind.is_term())
    }
}
