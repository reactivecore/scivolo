// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Calls of an extension method from another one of the same `extension` clause.

use super::{Pt, Typer};
use crate::ctx::Ctx;
use crate::symbols::Completion;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{NodeId, Span, TName, Tree};
use tasty::tags::EXTENSION;
use tasty::{Kind, SymbolId};

impl Typer<'_> {
    /// Identifier `id` naming a sibling of the enclosing extension method, typed as a selection
    /// from their shared receiver (dotty's `localExtensionSelection`).
    pub fn local_extension_selection(
        &mut self,
        id: NodeId,
        name: TName,
        found: &[SymbolId],
        pt: Pt,
        ctx: Ctx,
    ) -> Option<TNodeId> {
        if let Pt::Fun(i) = pt
            && let [a] = self.protos[i].args[..]
            && self.splices.contains_key(&a)
        {
            return None;
        }
        let mut owner = Some(ctx.owner);
        let xmethod = loop {
            let sym = self.u.symbol(owner?);
            if sym.kind == Kind::Def && sym.flags.has(EXTENSION) {
                break owner?;
            }
            owner = sym.owner;
        };
        let xparam = self.lead_param(xmethod)?;
        let span_of = |t: &Self, p: SymbolId| t.syms.param_trees.get(&p).map(|&d| t.ast.span(d));
        let xspan = span_of(self, xparam);
        let sibling = found.iter().any(|&s| {
            self.u.symbol(s).flags.has(EXTENSION)
                && self
                    .lead_param(s)
                    .is_some_and(|p| p == xparam || xspan.is_some() && span_of(self, p) == xspan)
        });
        if !sibling {
            return None;
        }
        let span = self.ast.span(id);
        let xname = self.build().term_name(xparam);
        let tpe = self.ref_type(None, xparam);
        let at = Span::synthetic(span.start(), span.start());
        let receiver = self.tpd.node(T::Ident { name: xname }, at, Some(tpe), Some(xparam));
        let qualifier = self.spliced(receiver);
        let select = self.ast.node(Tree::Select { qualifier, name });
        self.ast.with_span(select, span);
        Some(self.typed(select, pt, ctx))
    }

    /// The receiver parameter of script extension method `m` (dotty's `leadParamOf`).
    fn lead_param(&mut self, m: SymbolId) -> Option<SymbolId> {
        if matches!(self.syms.completions.get(&m), Some(Completion::Pending { .. })) {
            self.complete(m);
        }
        let clauses = self.syms.param_clauses.get(&m)?;
        let right = self.u.symbol(m).name.ends_with(':');
        let [p] = clauses.get(usize::from(right))?[..] else { return None };
        Some(p)
    }
}
