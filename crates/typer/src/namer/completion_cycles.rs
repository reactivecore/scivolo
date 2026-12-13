// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeErrors.scala
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! Definitions whose infos are needed while they are being computed (dotty's
//! `CyclicReference.toMessage`).

use super::cyclic_errors::EXPLAIN_CYCLIC;
use crate::ctx::Ctx;
use crate::symbols::Completion;
use crate::tpd::TNodeId;
use crate::typer::Typer;
use crate::typer::errors::message;
use syntax::ast::flags as f;
use syntax::ast::{NodeId, Span, Tree};
use syntax::diag::ErrorMessageId::{
    CyclicReferenceInvolving, OverloadedOrRecursiveMethodNeedsResultType, RecursiveValueNeedsResultType,
};
use tasty::{Kind, SymbolId};

/// A definition whose info was needed while it was being computed.
#[derive(Clone, Copy)]
pub struct Cycle {
    pub sym: SymbolId,
    /// Whether references alone lead from its definition back to it, as `g` in
    /// `def g(n: Int) = g(n - 1)`: no class, check of overrides or extension method on the way
    /// needed an info that dotty may compute later or not at all.
    by_references: bool,
}

/// A definition whose info is being computed.
#[derive(Clone, Copy)]
pub struct Computed {
    sym: SymbolId,
    /// Whether an identifier or selection that names it needed the info.
    referenced: bool,
}

impl Typer<'_> {
    /// Records that the info of `sym` is needed while it is being computed, unless a cycle is
    /// recorded.
    pub fn record_cycle(&mut self, sym: SymbolId) {
        let needed = self.needed(sym);
        let inner = self.syms.completing.iter().rev().take_while(|c| c.sym != sym);
        let by_references = inner.chain([&needed]).all(|c| {
            let extension = self.syms.flags_of(c.sym).is(f::EXTENSION_METHOD);
            c.referenced && !extension && self.u.symbol(c.sym).kind != Kind::Class
        });
        self.syms.cycle.get_or_insert(Cycle { sym, by_references });
    }

    /// Reports at the point of tree `id`, typed in `ctx`, an application's function, that it needs
    /// the info of the definition of `cycle` while that is being computed, and returns an error
    /// tree: E044 for a method and E045 for a value if the type of a definition around `id` is
    /// being inferred, else E046. Refuses a local given or implicit value, and a cycle that not only
    /// references lead through, as one through a class.
    pub fn cyclic_reference_tree(&mut self, id: NodeId, cycle: Cycle, ctx: Ctx) -> TNodeId {
        if !cycle.by_references {
            return self.unsupported(id, "cyclic reference through a class, check or extension method");
        }
        let cyclic = cycle.sym;
        let denot = self.syms.described(self.u, cyclic);
        let (kind, flags) = (self.u.symbol(cyclic).kind, self.syms.flags_of(cyclic));
        let is_term = !self.u.is_type_symbol(cyclic);
        let is_local = self.u.symbol(cyclic).owner.is_some_and(|o| !self.u.is_type_symbol(o));
        let inferring = is_term && self.is_inferring(ctx.owner);
        let (code, text) = match kind {
            Kind::Def if inferring => (
                OverloadedOrRecursiveMethodNeedsResultType,
                format!("Overloaded or recursive {denot} needs return type"),
            ),
            _ if inferring => (RecursiveValueNeedsResultType, format!("Recursive {denot} needs type")),
            _ if is_term && is_local && kind != Kind::Def && flags.is_one_of(f::GIVEN.or(f::IMPLICIT)) => {
                return self.unsupported(id, "cyclic reference to a local implicit value");
            }
            _ => (CyclicReferenceInvolving, format!("Cyclic reference involving {denot}")),
        };

        let at = self.ast.span(self.applied_function(id)).focus();
        self.error_at(at, message(code, "Cyclic", true, text + EXPLAIN_CYCLIC));
        self.error_tree(self.ast.span(id))
    }

    /// The function of application `id`, as `a.f` of `a.f[T](x)(y)`; another tree itself.
    fn applied_function(&self, id: NodeId) -> NodeId {
        let mut at = id;
        while let Tree::Apply { fun, .. } | Tree::TypeApply { fun, .. } = *self.ast.tree(at) {
            at = fun;
        }
        at
    }

    /// Determines whether the tree being typed, or its function, names `sym`, whose info it needs.
    pub fn needed(&self, sym: SymbolId) -> Computed {
        let name = self.syms.naming.and_then(|id| match *self.ast.tree(self.applied_function(id)) {
            Tree::Ident { name } | Tree::Select { name, .. } => Some(name),
            _ => None,
        });
        let referenced = name.is_some_and(|n| self.text(n.name) == self.u.symbol(sym).name);
        Computed { sym, referenced }
    }

    /// Whether the type of `owner` or of a definition around it is being inferred (dotty's
    /// `Mode.InferringReturnType`).
    fn is_inferring(&self, owner: SymbolId) -> bool {
        std::iter::successors(Some(owner), |&o| self.u.symbol(o).owner).any(|o| {
            let Some(&Completion::Completing(tree)) = self.syms.completions.get(&o) else { return false };
            match *self.ast.tree(tree) {
                Tree::ValDef { tpt, .. } | Tree::DefDef { tpt, .. } => self.is_inferred_tpt(tpt),
                _ => false,
            }
        })
    }

    /// Refuses a definition whose info was needed while it was being computed, if no tree being
    /// typed needed it.
    pub fn refuse_untyped_cycle(&mut self) {
        let Some(cycle) = self.syms.cycle.take() else { return };
        let span = self.syms.def_trees.get(&cycle.sym).map_or(Span::NONE, |&d| self.ast.span(d));
        self.unsupported_at(span, "cyclic reference outside a tree");
    }
}
