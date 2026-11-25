// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! The parameters of a constructor of a JS class set from the JS arguments and the class
//! captures (dotty's `genJSClassCtorDispatch`).

use super::js_dispatch::Registry;
use super::js_overloads::Overload;
use super::{Gen, ir};
use lower::Result;
use sjsir::{LocalIdent, LocalName, ParamDef, Position, Tree, TreeKind};
use tasty::SymbolId;

impl Gen<'_, '_> {
    /// Assigns the class captures and then the Scala arguments of the JS arguments of `registry`
    /// to the parameters of constructor `o`, then gives its number (dotty's body of
    /// `genJSClassCtorDispatch`).
    pub fn gen_ctor_dispatch_body(&mut self, o: &Overload, registry: &Registry) -> Result<Tree> {
        let (params, num) = o.ctor.clone().expect("a constructor");
        let mut stats = Vec::new();
        let mut normal = Vec::new();
        for s in params {
            let capture = self.js_class_captures.iter().find(|(p, _)| *p == s).map(|(_, c)| c.clone());
            let Some(capture) = capture else {
                normal.push(s);
                continue;
            };
            let lhs = Box::new(self.var_ref(s, o.pos.clone())?);
            let value = TreeKind::VarRef { name: capture.name.name, tpe: capture.ptpe };
            let rhs = Box::new(Tree::new(value, o.pos.clone()));
            stats.push(Tree::new(TreeKind::Assign { lhs, rhs }, o.pos.clone()));
        }
        let mut prev = Vec::new();
        for (i, &s) in normal.iter().enumerate() {
            let rhs = Box::new(self.gen_scala_arg((&o.exported, i), registry, &prev, &o.pos)?);
            let lhs = self.var_ref(s, o.pos.clone())?;
            prev.push(lhs.clone());
            stats.push(Tree::new(TreeKind::Assign { lhs: Box::new(lhs), rhs }, o.pos.clone()));
        }
        stats.push(Tree::new(TreeKind::IntLiteral(num), o.pos.clone()));
        Ok(Tree::block(stats, o.pos.clone()))
    }

    /// Builds the class capture at `pos` giving constructor parameter `p` its value, named after
    /// it.
    pub fn capture_param(&mut self, p: SymbolId, pos: &Position) -> Result<ParamDef> {
        let name = self.l.u.symbol(p).name.clone();
        let name = LocalIdent { name: ir(LocalName::new(self.locals.fresh(Some(&name))))?, pos: pos.clone() };
        let erased = self.symbol_erasure(p);
        let ptpe = self.ir_type(&erased)?;
        let original_name = self.original_local_name(p);
        Ok(ParamDef { name, original_name, ptpe, mutable: false, pos: pos.clone() })
    }
}
