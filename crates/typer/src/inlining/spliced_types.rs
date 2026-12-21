// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/quoted/PickledQuotes.scala
//! The types spliced into a quote (dotty's `PickledQuotes.spliceTypes`).

use super::{Copies, Reflect};
use crate::tpd::TreeTypeMap;
use crate::typer::Refusal;
use crate::unpickle::{Quote, QuoteHole};
use rustc_hash::FxHashMap;
use tasty::TypeId;

/// The tree of a quote with its types spliced, its term holes, what was copied for it, and the
/// annotation trees of its definitions if it has no spliced types.
pub struct SplicedQuote {
    pub root: crate::tpd::TNodeId,
    pub holes: Vec<QuoteHole>,
    pub copies: Copies,
    pub annotations: Vec<(tasty::SymbolId, Vec<crate::tpd::TNodeId>)>,
}

impl Reflect<'_> {
    /// Replaces the spliced type definitions of `quote`, as `T` in `'{ id[T]($x) }`, by the types
    /// they stand for, in its trees, the arguments of its holes and the types of the symbols it
    /// defines (dotty's `PickledQuotes.spliceTypes`): the quote is copied with fresh symbols.
    pub fn splice_types(&mut self, quote: Quote) -> Result<SplicedQuote, Refusal> {
        let Quote { root, spliced, holes, annotations, .. } = quote;
        if spliced.is_empty() {
            return Ok(SplicedQuote { root, holes, copies: Copies::default(), annotations });
        }
        let by_node: FxHashMap<_, _> = holes.iter().enumerate().map(|(i, h)| (h.node, i)).collect();
        let refs: FxHashMap<_, TypeId> = spliced.into_iter().collect();
        let mut copied: Vec<Option<QuoteHole>> = holes.iter().map(|_| None).collect();

        let (root, copies) = self.copying(|i| {
            let mut failed = None;
            let mut m = TreeTypeMap { refs, ..TreeTypeMap::default() };
            let root = i.copy(&mut m, root, &mut |i, m, t| {
                let &n = by_node.get(&t)?;
                let mut inner = m.clone();
                let mut copy = |t| i.copy(&mut inner, t, &mut |_, _, _| None);
                let hole = copy(t).and_then(|node| {
                    let args = holes[n].args.iter().map(|&a| copy(a)).collect::<Result<_, _>>()?;
                    Ok(QuoteHole { node, index: holes[n].index, args })
                });
                match hole {
                    Ok(hole) => Some(copied[n].insert(hole).node),
                    Err(e) => {
                        failed.get_or_insert(e);
                        Some(t)
                    }
                }
            })?;
            failed.map_or(Ok(root), Err)
        })?;

        let holes = copied.into_iter().collect::<Option<_>>();
        let holes = holes.ok_or(Refusal::internal("a quote hole outside the quote's tree"))?;
        Ok(SplicedQuote { root, holes, copies, annotations: Vec::new() })
    }
}
