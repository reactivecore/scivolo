// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//   compiler/src/dotty/tools/dotc/ast/Trees.scala

use super::Fallible;
use crate::host::Host;
use tasty::TypeId;
use typer::inlining::Reflect;
use typer::tpd::{TNodeId, Tpd, Tree as T};

impl Host {
    /// Makes `Inlined(call, bindings, expansion)`.
    pub fn inlined(
        &mut self,
        call: Option<TNodeId>,
        expansion: TNodeId,
        bindings: Vec<TNodeId>,
    ) -> Fallible<TNodeId> {
        self.reflect().inlined(call, &bindings, expansion)
    }
}

/// Makes `Inlined.copy(original)(call, bindings, expansion)` at the span of `r`: an expansion
/// without a span takes that of `original`'s, and the copy keeps `original`'s type if the
/// expansion's type and the bindings' symbols are its own (dotty's `cpy.Inlined`).
pub fn copied(
    r: &mut Reflect<'_>,
    original: TNodeId,
    call: Option<TNodeId>,
    bindings: &[TNodeId],
    expansion: TNodeId,
) -> Fallible<TNodeId> {
    if let Some(tpe) = unchanged_type(r.tpd, original, bindings, expansion) {
        let bindings = r.tpd.list(bindings);
        return Ok(r.tpd.node(T::Inlined { call, bindings, expansion }, r.span, Some(tpe), None));
    }
    r.inlined(call, bindings, expansion)
}

/// The type of `original` if `expansion` has the type of its expansion and `bindings` define the
/// symbols of its bindings.
fn unchanged_type(
    tpd: &mut Tpd,
    original: TNodeId,
    bindings: &[TNodeId],
    expansion: TNodeId,
) -> Option<TypeId> {
    let T::Inlined { bindings: old, expansion: from, .. } = *tpd.tree(original) else { return None };
    if !tpd.span(expansion).exists() {
        tpd.get_mut(expansion).span = tpd.span(from);
    }
    let symbols = |bs: &[TNodeId]| bs.iter().map(|&b| tpd.sym(b)).collect::<Vec<_>>();
    let same = tpd.get(expansion).tpe == tpd.get(from).tpe && symbols(bindings) == symbols(tpd.items(old));
    tpd.get(original).tpe.filter(|_| same)
}
