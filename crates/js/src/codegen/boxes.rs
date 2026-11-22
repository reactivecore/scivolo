// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Instances of hijacked classes, `new java.lang.Integer(1)` (dotty's `genNewHijackedClass`).

use super::{Gen, ir};
use lower::Result;
use sjsir::{ApplyFlags, MethodIdent, MethodName, Position, SimpleMethodName, Tree, TreeKind, Type, TypeRef};
use tasty::SymbolId;
use typer::tpd::TNodeId;

/// The simple name of the static method of a hijacked class standing for its constructor.
const NEW: &str = "new";

impl Gen<'_, '_> {
    /// Generates `new C(args)` of hijacked class `class` through constructor `ctor`: a call of
    /// `C.new` with the constructor's parameter types, returning a `C`.
    pub fn gen_new_hijacked(
        &mut self,
        class: SymbolId,
        ctor: SymbolId,
        args: &[TNodeId],
        pos: Position,
    ) -> Result<Tree> {
        let class_name = self.class_name(class)?;
        let init = self.method_name(ctor)?;
        let simple = ir(SimpleMethodName::new(NEW))?;
        let result = TypeRef::Class(class_name.clone());
        let name = ir(MethodName::new(simple, init.param_type_refs, result))?;
        let method = MethodIdent { name, pos: pos.clone() };
        let args = args.iter().map(|&a| self.gen_expr(a)).collect::<Result<Vec<_>>>()?;
        let tpe = Type::Class { name: class_name.clone(), nullable: true, exact: false };
        let kind = TreeKind::ApplyStatic { flags: ApplyFlags::default(), class_name, method, args, tpe };
        Ok(Tree::new(kind, pos))
    }
}
