// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/quoted/PickledQuotes.scala
//! The holes of the types spliced into a quote.

use super::quotes::unpickler;
use super::{Refusal, Unpickler};
use crate::tpd::Tpd;
use syntax::names::Names;
use tasty::tags::{BLOCK, HOLE, TYPEBOUNDStpt, TYPEDEF};
use tasty::{NodeId, SymbolId, Universe, View, view};

/// The hole of a type spliced into a quote.
pub struct TypeHole {
    pub node: NodeId,
    /// Whether it is the upper bound of its definition.
    pub of_bounds: bool,
}

/// Lists the indices of the holes of the types spliced into the quote or type quote of Scala 3.0 or
/// 3.1 whose TASTy is `bytes`, owned by `owner`, in the order of their definitions.
pub fn type_hole_indices(
    u: &mut Universe,
    tpd: &mut Tpd,
    names: &mut Names,
    (bytes, owner): (Vec<u8>, SymbolId),
) -> Result<Vec<u32>, Refusal> {
    let (p, root) = unpickler(u, tpd, names, (bytes, owner))?;
    let body = match view(p.ast(), root) {
        View::Inlined { expr, .. } => expr,
        _ => root,
    };
    Ok(p.spliced_type_holes(body).iter().map(|h| p.ast().node(h.node).a as u32).collect())
}

impl Unpickler<'_> {
    /// Finds the hole of each type definition the quote at `id` starts with, none if it starts with
    /// none: the right-hand side, or the upper bound in `type T >: lo <: hi` of Scala 3.0 and 3.1.
    pub fn spliced_type_holes(&self, id: NodeId) -> Vec<TypeHole> {
        let k = self.kids(id);
        if self.tag(id) != BLOCK || k.len() < 2 {
            return Vec::new();
        }
        let hole = |&def: &NodeId| {
            let rhs = self.ast().deref(*self.kids(def).first().filter(|_| self.tag(def) == TYPEDEF)?);
            let of_bounds = self.tag(rhs) == TYPEBOUNDStpt;
            let node = if of_bounds { self.ast().deref(*self.kids(rhs).get(1)?) } else { rhs };
            (self.tag(node) == HOLE).then_some(TypeHole { node, of_bounds })
        };
        k[1..].iter().map(hole).collect::<Option<_>>().unwrap_or_default()
    }
}
