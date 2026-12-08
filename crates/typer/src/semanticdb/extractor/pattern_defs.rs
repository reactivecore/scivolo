// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/ExtractSemanticDB.scala

use super::{Extractor, has_length};
use crate::tpd::{TNodeId, Tree};

impl Extractor<'_> {
    /// Determines the scrutinee and the pattern of the match that right-hand side `rhs` of a
    /// pattern definition `val pat = scrutinee` is (dotty's `PatternValDef`).
    pub fn pattern_def(&self, rhs: TNodeId) -> Option<(TNodeId, TNodeId)> {
        let Tree::Match { selector: Some(selector), cases, .. } = *self.tpd.tree(rhs) else { return None };
        let Tree::Typed { expr, tpt } = *self.tpd.tree(selector) else { return None };
        let at = self.tpd.span(tpt);
        let &[case] = self.tpd.items(cases) else { return None };
        let Tree::CaseDef { pat, .. } = *self.tpd.tree(case) else { return None };
        (at.exists() && !has_length(at)).then_some((expr, pat))
    }

    /// Determines the trees of pattern `pat` that refer to symbols: extractors, the types of
    /// typed patterns and stable identifiers, in dotty's order (`PatternValDef.collectPats`).
    pub fn pattern_references(&self, pat: TNodeId) -> Vec<TNodeId> {
        let mut found = Vec::new();
        let mut pending = vec![pat];
        while let Some(p) = pending.pop() {
            let (mut refs, inner) = match *self.tpd.tree(p) {
                Tree::Typed { expr, tpt } => match *self.tpd.tree(expr) {
                    Tree::UnApply { fun, patterns, .. } => (vec![fun, tpt], Some(patterns)),
                    Tree::Ident { .. } => (vec![expr, tpt], None),
                    _ => (Vec::new(), None),
                },
                Tree::UnApply { fun, patterns, .. } => (vec![fun], Some(patterns)),
                Tree::Ident { .. } => (vec![p], None),
                _ => (Vec::new(), None),
            };
            refs.reverse();
            found.extend(refs);
            inner.into_iter().for_each(|l| pending.extend(self.tpd.items(l).iter().rev()));
        }
        found.reverse();
        found
    }
}
