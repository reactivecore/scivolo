// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/quoted/PickledQuotes.scala
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! `Symbol.spliceOwner`.

use super::decode::{NO_ARGUMENTS, symbol};
use super::{Fallible, unsupported};
use crate::host::Host;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree as T};

impl Host {
    /// Determines `Symbol.spliceOwner` of the `Quotes` that are the `asQuotes` of symbol `owner`
    /// (`-1` for none) and fill the holes `holes`, pairs of a quote and its hole, outermost first:
    /// the innermost `val` or `def` around the innermost hole in its quote, else around the next
    /// hole out, else `owner`, else the annotated definition while annotating, else the macro's
    /// owner (dotty's `ctx.owner` of `Quotes` filling a hole in `spliceTerms`, which its `TreeMap`
    /// sets to each definition it enters). Refused for a hole in a class body outside its
    /// definitions, owned by the class's local dummy or its constructor in dotty.
    pub fn splice_owner(&mut self, owner: i32, holes: Vec<i32>) -> Fallible<SymbolId> {
        for pair in holes.rchunks(2) {
            let &[quote, hole] = pair else { return Err(NO_ARGUMENTS) };
            let (root, placeholder) = self.hole_at(quote, hole)?;
            match self.definition_around(root, placeholder) {
                Some(Some(s)) if self.u.is_class(s) => {
                    return unsupported(
                        "Symbol.spliceOwner in a splice of a class body outside its definitions",
                    );
                }
                Some(Some(s)) => return Ok(s),
                _ => {}
            }
        }
        if owner >= 0 {
            return symbol(owner);
        }
        Ok(if self.annotating { self.owner } else { self.macro_owner() })
    }

    /// The innermost definition under `t` around `placeholder`: `None` if `t` does not hold it,
    /// `Some(None)` if no definition is around it.
    fn definition_around(&self, t: TNodeId, placeholder: TNodeId) -> Option<Option<SymbolId>> {
        if t == placeholder {
            return Some(None);
        }
        let inner = self.tpd.children(t).into_iter().find_map(|c| self.definition_around(c, placeholder))?;
        let defines = matches!(self.tpd.tree(t), T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. });
        Some(inner.or_else(|| self.tpd.sym(t).filter(|_| defines)))
    }
}
