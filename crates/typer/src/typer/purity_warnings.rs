// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The warnings about pure expressions in statement position or discarded for `Unit` (dotty's
//! `checkStatementPurity`).

use super::Typer;
use super::shown_types::is_concrete_part;
use super::type_ops::TypeOps;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::constant::Constant;
use syntax::config::Lint;
use syntax::diag::{ErrorMessageId, Message};
use tasty::{NOTHING, Type, TypeId, TypeVars};

/// Dotty's `MessageKind.PotentialIssue`, as shown.
const POTENTIAL_ISSUE: &str = "Potential Issue";

impl Typer<'_> {
    /// Warns at `at` about pure statement `tree`, unless it is an inline call expanding to `()`.
    pub fn check_statement_purity(&mut self, tree: TNodeId, at: syntax::ast::Span) {
        let callee = self.tpd.meth_part(tree);
        let constr_call = self.tpd.sym(callee).is_some_and(|s| self.u.symbol(s).name == nme::CONSTRUCTOR)
            && matches!(*self.tpd.tree(callee), T::Select { qualifier, .. }
                if matches!(self.tpd.tree(qualifier), T::This { .. } | T::Super { .. }));
        let unit_inline = matches!(*self.tpd.tree(tree), T::Inlined { bindings, expansion, .. }
            if self.tpd.items(bindings).is_empty()
                && matches!(self.tpd.tree(expansion), T::Literal { value: Constant::Unit }));
        if self.is_pure_expr(tree) && !constr_call && !unit_inline {
            let text = "A pure expression does nothing in statement position";
            let msg =
                Message::of_kind(ErrorMessageId::PureExpressionInStatementPosition, POTENTIAL_ISSUE, text);
            self.diags.warning_at(at.start(), at.end(), at.point(), msg);
        }
    }

    /// Warns about pure expression `tree` whose value is discarded for an expected `Unit`, unless
    /// it is ascribed `Unit` (dotty's `withDiscardWarnable`).
    pub fn check_unit_purity(&mut self, tree: TNodeId) {
        if self.is_pure_expr(tree) && !self.discard_exempt(tree) {
            let tpe = self.tpd.tpe(tree);
            let widened = self.u.widen(tpe);
            let shown = self.plain_text(widened).unwrap_or_else(|| self.types().show_type(widened));
            let text = format!("Discarded non-Unit value of type {shown}. Add `: Unit` to discard silently.");
            let msg = Message::of_kind(ErrorMessageId::PureUnitExpression, POTENTIAL_ISSUE, text);
            let at = self.tpd.span(tree).point();
            self.diags.warning(at, msg);
        }
    }

    /// Warns under `-Wvalue-discard` about `tree`, whose value is discarded for an expected
    /// `Unit`, unless it is ascribed `Unit` or a call whose result is a singleton type, as
    /// `buf += x` (dotty's `checkValueDiscard`, its `isThisTypeResult` widened to all singletons).
    pub fn check_value_discard(&mut self, tree: TNodeId) {
        if !self.lints.has(Lint::ValueDiscard) {
            return;
        }
        let mut warnable = tree;
        while let T::Inlined { call, expansion, .. } = *self.tpd.tree(warnable) {
            if call.is_some_and(|c| self.discard_exempt(c)) {
                return;
            }
            warnable = expansion;
        }
        if self.discard_exempt(warnable) {
            return;
        }
        let shown = self.discarded_type(warnable);
        let text = format!("discarded non-Unit value of type {shown}. Add `: Unit` to discard silently.");
        let msg = Message::of_kind(ErrorMessageId::ValueDiscarding, POTENTIAL_ISSUE, text);
        let span = self.tpd.span(tree);
        self.diags.warning_at(span.start(), span.end(), span.point(), msg);
    }

    /// Shows the type of `tree`, whose value is discarded, an open type variable by its lower bound
    /// if it has one, else its upper bound, to which it is instantiated then: `List[Any]` for `mk`
    /// of `def mk[A]: List[A]`.
    fn discarded_type(&mut self, tree: TNodeId) -> String {
        let widened = self.u.widen(self.tpd.tpe(tree));
        if let Some(text) = self.plain_text(widened) {
            return text;
        }
        let mut types = self.types();
        let open = types.zonk(widened);
        let TypeOps { u, constraint, .. } = &mut types;
        let shown = u.map_type(open, &mut |u, part| {
            let (lo, hi) = constraint.bounds(u.var(part)?);
            Some(if lo == NOTHING { hi } else { lo })
        });
        let plain = self.plain_text(shown).or_else(|| self.text_with_lambdas(shown));
        plain.unwrap_or_else(|| self.types().show_type(shown))
    }

    /// Shows `t`, which may hold type lambdas, as dotty's messages do: `Box[[_] =>> Any, Any]`.
    /// `None` if it has a part besides them that dotty may show in another way.
    fn text_with_lambdas(&mut self, t: TypeId) -> Option<String> {
        let shown = self.type_parts(t).into_iter().all(|part| match self.u.ty(part) {
            Type::Lambda { .. } | Type::Bounds(..) | Type::Param(..) => true,
            Type::Constant(..) | Type::Str(_) | Type::TermRef(..) => false,
            _ => is_concrete_part(self.u, part) && self.shown_as_dotty(part),
        });
        shown.then(|| self.u.show_user(t))
    }

    /// Whether the value of `tree` may be discarded silently: it is ascribed `Unit`, of a `this`
    /// type, or a call of a method whose result is a singleton type.
    fn discard_exempt(&mut self, tree: TNodeId) -> bool {
        let span = self.tpd.span(tree);
        if self.unit_ascribed.contains(&(span.start(), span.end())) {
            return true;
        }
        let singleton = |t: &Self, tpe| {
            matches!(*t.u.ty(tpe), Type::This(_) | Type::TermRef(..))
                || matches!(*t.u.ty(tpe), Type::Sym(_, s) if t.u.symbol(s).kind.is_term())
        };
        let callee = self.tpd.meth_part(tree);
        match self.tpd.sym(callee).filter(|_| matches!(self.tpd.tree(callee), T::Select { .. })) {
            Some(m) => {
                let info = self.u.info(m);
                let result = self.u.result_type(info);
                singleton(self, result)
            }
            None => matches!(*self.u.ty(self.tpd.tpe(tree)), Type::This(_)),
        }
    }
}
