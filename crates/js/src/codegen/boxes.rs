// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Boxes: instances of hijacked classes, `new java.lang.Integer(1)` (dotty's
//! `genNewHijackedClass`), and the values closures take and give (dotty's `box`, `unbox`).

use super::encode::BOXED_UNIT_CLASS;
use super::{Gen, ir};
use lower::Result;
use sjsir::{ApplyFlags, MethodIdent, MethodName, Position, SimpleMethodName, Tree, TreeKind, Type, TypeRef};
use tasty::{Erased, SymbolId};
use typer::tpd::TNodeId;

/// The simple name of the static method of a hijacked class standing for its constructor.
const NEW: &str = "new";
/// The erasure letters of the primitives whose boxes are JS primitives.
const BOXED_PRIMITIVES: &str = "zcbsijfd";

impl Gen<'_, '_> {
    /// Tells whether instances of class `c` are JS primitives, which `new` does not create
    /// (dotty's `isHijackedClass`): `String`, the primitives' boxes and the units'.
    pub fn is_hijacked(&self, c: SymbolId) -> bool {
        let name = self.l.u.binary_name(c);
        let boxed = BOXED_PRIMITIVES.chars().any(|p| lower::boxed_class(p) == Some(name.as_str()));
        c == self.l.u.defn().string || boxed || name == tasty::defn::BOXED_UNIT || name == BOXED_UNIT_CLASS
    }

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

    /// Unboxes `value`, a closure's parameter, to erased type `tpe` (dotty's `unbox`).
    pub fn unboxed(&mut self, value: Tree, tpe: &Erased, pos: &Position) -> Result<Tree> {
        Ok(match (tpe, self.ir_type(tpe)?) {
            (Erased::Prim(_), t) => {
                Tree::new(TreeKind::AsInstanceOf { expr: Box::new(value), tpe: t }, pos.clone())
            }
            (Erased::Unit, _) => value,
            (_, t) => self.as_instance_of(value, &t, pos.clone())?,
        })
    }
}

/// Boxes `body` of erased type `tpe`: a unit body followed by `undefined` (dotty's `box`).
pub fn boxed(body: Tree, tpe: &Erased, pos: &Position) -> Tree {
    match tpe {
        Erased::Unit => Tree::block(vec![body, Tree::new(TreeKind::Undefined, pos.clone())], pos.clone()),
        _ => body,
    }
}
