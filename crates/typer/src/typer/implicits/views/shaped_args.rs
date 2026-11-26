// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! A selection whose members the shapes of its function arguments exclude, retried on the
//! qualifier (dotty's `tryWithImplicitOnQualifier` after the member's application fails with
//! `WrongNumberOfParameters`).

use super::super::super::{Pt, Typer};
use super::qualifier::QualifierView;
use super::{Goal, Viewed};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use syntax::ast::Tree;
use tasty::{SymbolId, TypeId};

impl Typer<'_> {
    /// Decides how selection `qual.name` is retried when the shapes of the function arguments of
    /// `proto` exclude all of `syms`, its members as seen from `prefix`, as `q.map((a, b) => a)`
    /// for `def map[P](f: Path[T] => P)` beside an extension `map` of a two-parameter function in
    /// the companion of `q`'s class: as a call of an extension method in scope that takes `qual`,
    /// else through an implicit value's or companion's extension method, else on `qual`
    /// converted; `None` if the shapes leave a member, there is no function argument, or no view
    /// is found.
    pub fn shaped_args_view(
        &mut self,
        qual: TNodeId,
        (prefix, syms): (TypeId, &[SymbolId]),
        name: &str,
        proto: usize,
        ctx: Ctx,
    ) -> Option<QualifierView> {
        let args = self.protos[proto].args.clone();
        if !args.iter().any(|&a| matches!(self.ast.tree(a), Tree::Function { .. })) {
            return None;
        }
        if !self.shapes_exclude(syms, prefix, proto, ctx).unwrap_or(false) {
            return None;
        }

        if self.extension_visible(name, ctx) && !self.extensions_reject(qual, name, Pt::Any, ctx) {
            return Some(QualifierView::Extension);
        }
        match self.viewed(qual, Goal::Member(name), ctx) {
            Ok(Some(Viewed::Extension(c))) => Some(QualifierView::Implicit(c)),
            Ok(Some(Viewed::Converted(q))) => Some(QualifierView::Converted(q)),
            _ => None,
        }
    }
}
