// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! `throw`, `synchronized`, matches and `try` (dotty's `genThrow`, `genSynchronized`,
//! `genMatch`, `genTry`).

use super::{Gen, unsupported};
use lower::Result;
use sjsir::{Position, Tree, TreeKind, UnaryOp};
use typer::tpd::TNodeId;

/// The class wrapping JS values thrown as Scala exceptions.
const JAVASCRIPT_EXCEPTION: &str = "scala.scalajs.js.JavaScriptException";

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

    /// Generates match `t` (dotty's `genMatch`).
    pub fn gen_match(&mut self, t: TNodeId, _stat: bool) -> Result<Tree> {
        unsupported(self.l.tpd.span(t), "a switch match on Scala.js")
    }

    /// Generates `try` `t` (dotty's `genTry`).
    pub fn gen_try(&mut self, t: TNodeId, _stat: bool) -> Result<Tree> {
        unsupported(self.l.tpd.span(t), "a `try` on Scala.js")
    }
}
