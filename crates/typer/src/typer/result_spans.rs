//! The parts of a tree that are typed with its expected type.

use super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::Span;

impl Typer<'_> {
    /// Collects into `spans` the spans of `t` and of the parts that have `t`'s expected type: a
    /// block's result, the branches of an `if`, a `match` or a `try`, a named argument, a
    /// function value's body, the elements of a sequence argument.
    pub fn result_spans(&self, t: TNodeId, spans: &mut Vec<Span>) {
        spans.push(self.tpd.span(t));
        match *self.tpd.tree(t) {
            T::NamedArg { arg, .. } => self.result_spans(arg, spans),
            T::Typed { expr, .. } if matches!(self.tpd.tree(expr), T::SeqLiteral { .. }) => {
                self.result_spans(expr, spans)
            }
            T::SeqLiteral { elems, .. } => {
                self.tpd.items(elems).iter().for_each(|&e| self.result_spans(e, spans))
            }
            T::Block { stats, expr } if matches!(self.tpd.tree(expr), T::Closure { .. }) => {
                let bodies = self.closure_bodies(self.tpd.items(stats));
                bodies.into_iter().for_each(|b| self.result_spans(b, spans));
            }
            T::Block { expr, .. } => self.result_spans(expr, spans),
            T::If { thenp, elsep, .. } => {
                self.result_spans(thenp, spans);
                self.result_spans(elsep, spans);
            }
            T::Match { cases, .. } => {
                self.tpd.items(cases).iter().for_each(|&c| self.result_spans(c, spans));
            }
            T::CaseDef { body, .. } => self.result_spans(body, spans),
            T::Try { expr, cases, .. } => {
                self.result_spans(expr, spans);
                self.tpd.items(cases).iter().for_each(|&c| self.result_spans(c, spans));
            }
            _ => {}
        }
    }

    /// Returns the bodies of the methods among `stats`, the statements of a function value's block.
    pub fn closure_bodies(&self, stats: &[TNodeId]) -> Vec<TNodeId> {
        let body = |&stat: &TNodeId| match *self.tpd.tree(stat) {
            T::DefDef { rhs, .. } => rhs,
            _ => None,
        };
        stats.iter().filter_map(body).collect()
    }
}
