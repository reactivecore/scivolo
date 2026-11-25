// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Assignments (dotty's `Assign` case of `genStatOrExpr`, `genAssignableField`).

use super::refs::Qualifier;
use super::{Gen, unsupported};
use lower::Result;
use sjsir::{Position, Tree, TreeKind};
use tasty::SymbolId;
use tasty::tags::STATIC;
use typer::tpd::TNodeId;

impl Gen<'_, '_> {
    /// Generates assignment `lhs = rhs` at `pos`, none to the field of a native JS val, which JS
    /// holds (dotty's `Assign` case); refuses an assignment to a static field of another unit and to a
    /// member of another prefix than `this` or an object.
    pub fn gen_assign(&mut self, lhs: TNodeId, rhs: TNodeId, pos: Position) -> Result<Tree> {
        let s = self.l.tpd.sym(lhs).expect("an assigned symbol");
        if self.is_native_field(s) {
            return Ok(Tree::new(TreeKind::Skip, pos));
        }
        let member = self.l.u.symbol(s).owner.is_some_and(|o| self.l.u.is_class(o));
        let exported = self.is_exported_field(s);
        let target = match *self.l.tpd.tree(lhs) {
            _ if self.l.u.symbol(s).flags.has(STATIC) => self.static_field_target(s, lhs, pos.clone())?,
            _ if exported => self.exported_field(s, &pos)?,
            typer::tpd::Tree::Select { qualifier, .. } => {
                self.field(s, Qualifier::Tree(qualifier), pos.clone())?
            }
            _ => match self.ident_prefix(lhs) {
                Some(q) => self.field(s, q, pos.clone())?,
                None if member => {
                    return unsupported(
                        self.l.tpd.span(lhs),
                        "an assignment to a member of a path on Scala.js",
                    );
                }
                None => self.var_ref(s, pos.clone())?,
            },
        };
        let mut rhs = self.gen_expr(rhs)?;
        if exported || member && self.l.u.symbol(s).owner.is_some_and(|o| self.is_non_native_js_class(o)) {
            let erased = self.field_erasure(s);
            rhs = self.js_boxed(rhs, &erased, &pos)?;
        }
        Ok(Tree::new(TreeKind::Assign { lhs: Box::new(target), rhs: Box::new(rhs) }, pos))
    }

    /// Selects static field `f`, assigned by `lhs`, of the class being generated (dotty's
    /// `genAssignableField` of a `JavaStatic` symbol).
    fn static_field_target(&mut self, f: SymbolId, lhs: TNodeId, pos: Position) -> Result<Tree> {
        if self.l.u.symbol(f).owner != self.class {
            return unsupported(self.l.tpd.span(lhs), "an assignment to a static field on Scala.js");
        }
        let erased = self.symbol_erasure(f);
        let tpe = self.ir_type(&erased)?;
        let field = self.field_ident(f, &pos)?;
        Ok(Tree::new(TreeKind::SelectStatic { field, tpe }, pos))
    }
}
