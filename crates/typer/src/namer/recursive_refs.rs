// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeErrors.scala
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! A value or method without a declared type whose type is needed while it is inferred (dotty's
//! `CyclicReference.toMessage` in `Mode.InferringReturnType`).

use super::cyclic_errors::EXPLAIN_CYCLIC;
use crate::symbols::Completion;
use crate::typer::Typer;
use syntax::ast::{NodeId, Span, Tree};
use syntax::diag::{ErrorMessageId, Message, MessageId};
use tasty::tags::LAZY;
use tasty::{Kind, SymbolId, Type};

impl Typer<'_> {
    /// Reports value or method `sym`, defined by `tree` without a declared type and being
    /// completed, whose type is needed again, as `x` in `lazy val x = x` or `odd` in
    /// `def odd(n: Int) = !even(n); def even(n: Int) = !odd(n)`: dotty's
    /// `OverloadedOrRecursiveMethodNeedsResultType` (E044) or `RecursiveValueNeedsResultType`
    /// (E045) at the first reference to `sym`'s name in the right-hand side of the definition
    /// being completed innermost. Refused for one with a declared type, or where that right-hand
    /// side has no such reference.
    pub fn report_recursive_reference(&mut self, sym: SymbolId, tree: NodeId) {
        let error = self.u.intern_type(Type::Error);
        self.u.set_info(sym, error);
        let reference = match *self.ast.tree(tree) {
            Tree::ValDef { tpt, .. } | Tree::DefDef { tpt, .. } if self.is_inferred_tpt(tpt) => {
                self.innermost_reference(sym)
            }
            _ => None,
        };
        let Some(reference) = reference else {
            return self.unsupported_at(self.ast.span(tree), "cyclic reference");
        };

        let name = self.u.symbol(sym).name.clone();
        let (code, text) = match self.u.symbol(sym).kind {
            Kind::Def => {
                let text = format!("Overloaded or recursive method {name} needs return type");
                (ErrorMessageId::OverloadedOrRecursiveMethodNeedsResultType, text)
            }
            _ => {
                let lazy = if self.u.symbol(sym).flags.has(LAZY) { "lazy " } else { "" };
                (
                    ErrorMessageId::RecursiveValueNeedsResultType,
                    format!("Recursive {lazy}value {name} needs type"),
                )
            }
        };
        let id = MessageId { code, kind: "Cyclic", explained: true };
        let point = self.ast.span(reference).point();
        let text = format!("{text}{EXPLAIN_CYCLIC}");
        self.error_at(Span::new(point, point, point), Message { text, id: Some(id) });
    }

    /// The first identifier or selection of the name of `sym` in the right-hand side of the
    /// value or method being completed innermost.
    fn innermost_reference(&self, sym: SymbolId) -> Option<NodeId> {
        let inner = *self.syms.completing.last()?;
        let Some(&Completion::Completing(def)) = self.syms.completions.get(&inner) else { return None };
        let (Tree::ValDef { rhs, .. } | Tree::DefDef { rhs, .. }) = *self.ast.tree(def) else { return None };
        let name = self.u.symbol(sym).name.as_str();
        let names = |ast: &syntax::ast::Ast, n: NodeId| match *ast.tree(n) {
            Tree::Ident { name: found } | Tree::Select { name: found, .. } => self.text(found.name) == name,
            _ => false,
        };
        self.ast.subtrees(rhs?, &names).first().copied()
    }
}
