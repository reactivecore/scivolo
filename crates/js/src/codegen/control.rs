// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! `throw`, `synchronized`, matches and `try` (dotty's `genThrow`, `genSynchronized`,
//! `genMatch`, `genTry`).

use super::expr::expr_to_stat;
use super::{Gen, unsupported};
use lower::Result;
use lower::backend::is_wildcard;
use sjsir::{BinaryOp, MatchCase, Position, Tree, TreeKind, Type, UnaryOp};
use syntax::ast::Span;
use typer::tpd::{TNodeId, Tree as T};

/// The class wrapping JS values thrown as Scala exceptions.
pub const JAVASCRIPT_EXCEPTION: &str = "scala.scalajs.js.JavaScriptException";

fn unary(op: UnaryOp, lhs: Tree, pos: &Position) -> Tree {
    Tree::new(TreeKind::UnaryOp { op, lhs: Box::new(lhs) }, pos.clone())
}

impl Gen<'_, '_> {
    /// Throws `exception` (dotty's `genThrow`): unwrapped from its `Throwable` unless it is a new
    /// instance of a Scala exception.
    pub fn gen_throw(&mut self, exception: TNodeId, pos: Position) -> Result<Tree> {
        let e = self.gen_expr(exception)?;
        let plain = matches!(&e.kind, TreeKind::New { class_name, .. } if class_name.as_str() != JAVASCRIPT_EXCEPTION);
        Ok(match plain {
            true => unary(UnaryOp::Throw, e, &pos),
            false => {
                let checked = unary(UnaryOp::CheckNotNull, e, &pos);
                unary(UnaryOp::Throw, unary(UnaryOp::UnwrapFromThrowable, checked, &pos), &pos)
            }
        })
    }

    /// Generates `receiver.synchronized(body)` as `body` after a null check of the receiver
    /// (dotty's `genSynchronized`).
    pub fn gen_synchronized(
        &mut self,
        receiver: TNodeId,
        body: TNodeId,
        stat: bool,
        pos: Position,
    ) -> Result<Tree> {
        let r = self.gen_expr(receiver)?;
        let body = self.gen_stat_or_expr(body, stat)?;
        Ok(match &r.kind {
            TreeKind::VarRef { tpe, .. } if !tpe.is_nullable() => body,
            _ => Tree::block(vec![unary(UnaryOp::CheckNotNull, r, &pos), body], pos),
        })
    }

    /// Generates switch match `t` on an `Int` or a `String` (dotty's `genMatch`): an `if` for a
    /// single literal case, a block for none, else an IR `match`.
    pub fn gen_match(&mut self, t: TNodeId, stat: bool) -> Result<Tree> {
        let pos = self.pos_of(t);
        let span = self.l.tpd.span(t);
        let T::Match { selector: Some(selector), cases, .. } = *self.l.tpd.tree(t) else {
            return unsupported(span, "a match without selector on Scala.js");
        };
        let selector = self.gen_expr(selector)?;
        let string =
            |t: &Type| matches!(t, Type::Class { name, .. } if name.as_str() == sjsir::BOXED_STRING_CLASS);
        let selector_type = selector.tpe();
        if !matches!(selector_type, Type::Int | Type::Null | Type::Nothing) && !string(&selector_type) {
            return unsupported(span, "a switch match on this type on Scala.js");
        }
        let tpe = match self.tree_type(t)? {
            Type::Nothing => Type::Nothing,
            _ if stat => Type::Void,
            tpe => tpe,
        };

        let (mut clauses, mut default) = (Vec::new(), None);
        for c in self.l.tpd.items(cases).to_vec() {
            let T::CaseDef { pat, guard: None, body } = *self.l.tpd.tree(c) else {
                return unsupported(span, "a switch case with a guard on Scala.js");
            };
            let body = self.gen_stat_or_expr(body, stat)?;
            let alts = match self.l.tpd.tree(pat).clone() {
                T::Literal { .. } => vec![pat],
                T::Alternative { trees } => self.l.tpd.items(trees).to_vec(),
                _ if is_wildcard(self.l, pat) => {
                    default = Some(body);
                    continue;
                }
                _ => return unsupported(span, "a switch case other than literals on Scala.js"),
            };
            let alts =
                alts.into_iter().map(|a| self.matchable_literal(a, span)).collect::<Result<Vec<_>>>()?;
            clauses.push(MatchCase { alts, body });
        }
        let Some(default) = default else {
            return unsupported(span, "a switch match without default on Scala.js");
        };

        Ok(match clauses.len() {
            0 => Tree::block(vec![expr_to_stat(selector), default], pos),
            1 if clauses[0].alts.len() == 1 => {
                let MatchCase { mut alts, body } = clauses.pop().expect("one case");
                let alt = alts.pop().expect("one alternative");
                let op = match (&selector_type, alt.tpe()) {
                    (Type::Int, Type::Int) => BinaryOp::IntEq,
                    _ => BinaryOp::RefEq,
                };
                let cond = Box::new(Tree::new(
                    TreeKind::BinaryOp { op, lhs: Box::new(selector), rhs: Box::new(alt) },
                    pos.clone(),
                ));
                Tree::new(TreeKind::If { cond, thenp: Box::new(body), elsep: Box::new(default), tpe }, pos)
            }
            _ => {
                let (selector, default) = (Box::new(selector), Box::new(default));
                Tree::new(TreeKind::Match { selector, cases: clauses, default, tpe }, pos)
            }
        })
    }

    /// Generates literal pattern `t` of a switch: an `Int`, a `String` or `null`.
    fn matchable_literal(&mut self, t: TNodeId, span: Span) -> Result<Tree> {
        let T::Literal { .. } = self.l.tpd.tree(t) else {
            return unsupported(span, "a switch alternative other than a literal on Scala.js");
        };
        let lit = self.gen_expr(t)?;
        match lit.kind {
            TreeKind::IntLiteral(_) | TreeKind::StringLiteral(_) | TreeKind::Null => Ok(lit),
            _ => unsupported(span, "a switch on literals other than Int, String and null on Scala.js"),
        }
    }
}
