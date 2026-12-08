// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Universal equality of references (dotty's `genUniversalEqualityOp`, `genEqEqPrimitive`).

use super::encode::{ir_type, type_ref};
use super::{Gen, ir};
use lower::Result;
use lower::backend::equality::{Comparator, EqEq, eq_eq, erased_class};
use names::nme;
use sjsir::{
    ApplyFlags, BinaryOp, ClassName, LocalIdent, LocalName, MethodIdent, MethodName, Position,
    SimpleMethodName, Tree, TreeKind, Type, UnaryOp,
};
use tasty::Erased;
use typer::tpd::TNodeId;

/// The class of the static equality methods of boxed values.
const BOXES_RUN_TIME: &str = "scala.runtime.BoxesRunTime";
/// The class of `Number`, the parameter type of the `equalsNum…` methods.
const NUMBER: &str = "java.lang.Number";

impl Gen<'_, '_> {
    /// Generates `lhs == rhs`, `!(lhs == rhs)` if `negated`, of references `left` and `right`
    /// (dotty's `InterceptedMethods` for `!=`, then `genUniversalEqualityOp`): a reference
    /// comparison with a literal `null`, else `==`.
    pub fn gen_universal_equality(
        &mut self,
        (left, right): (TNodeId, TNodeId),
        (lhs, rhs): (Tree, Tree),
        negated: bool,
        pos: Position,
    ) -> Result<Tree> {
        let body = match matches!(lhs.kind, TreeKind::Null) || matches!(rhs.kind, TreeKind::Null) {
            true => {
                let (lhs, rhs) = (Box::new(lhs), Box::new(rhs));
                Tree::new(TreeKind::BinaryOp { op: BinaryOp::RefEq, lhs, rhs }, pos.clone())
            }
            false => self.gen_eq_eq(left, right, lhs, rhs, &pos)?,
        };
        Ok(match negated {
            true => Tree::new(TreeKind::UnaryOp { op: UnaryOp::BooleanNot, lhs: Box::new(body) }, pos),
            false => body,
        })
    }

    /// Generates `lhs == rhs` (dotty's `genEqEqPrimitive`): through `BoxesRunTime` if both may be
    /// boxed values, as `eq` of strings, else `equals` after a null test.
    fn gen_eq_eq(
        &mut self,
        left: TNodeId,
        right: TNodeId,
        lhs: Tree,
        rhs: Tree,
        pos: &Position,
    ) -> Result<Tree> {
        let eq = self.l.equality()?;
        let classes = [erased_class(self.l, left), erased_class(self.l, right)];
        let js_operand = classes.into_iter().flatten().any(|c| self.is_js_type(c));
        match eq_eq(self.l, left, right, js_operand)? {
            EqEq::Boxes(comparator) => return boxes_run_time_equals(comparator, lhs, rhs, pos),
            EqEq::SameString => {
                let (lhs, rhs) = (Box::new(lhs), Box::new(rhs));
                return Ok(Tree::new(TreeKind::BinaryOp { op: BinaryOp::RefEq, lhs, rhs }, pos.clone()));
            }
            EqEq::IsNull(_) | EqEq::Equals | EqEq::NullSafeEquals => {}
        }

        let (ltemp, lref) = self.temp(lhs, pos)?;
        let (rtemp, rref) = self.temp(rhs, pos)?;
        let null = || Box::new(Tree::new(TreeKind::Null, pos.clone()));
        let ref_eq = |v: &Tree| {
            Tree::new(
                TreeKind::BinaryOp { op: BinaryOp::RefEq, lhs: Box::new(v.clone()), rhs: null() },
                pos.clone(),
            )
        };
        let equals = self.apply_method(lref.clone(), eq.any_equals, vec![rref.clone()], pos)?;
        let test = TreeKind::If {
            cond: Box::new(ref_eq(&lref)),
            thenp: Box::new(ref_eq(&rref)),
            elsep: Box::new(equals),
            tpe: Type::Boolean,
        };
        Ok(Tree::block(vec![ltemp, rtemp, Tree::new(test, pos.clone())], pos.clone()))
    }

    /// Defines a fresh local of `value`, and returns the definition and a reference to it.
    fn temp(&mut self, value: Tree, pos: &Position) -> Result<(Tree, Tree)> {
        let name = ir(LocalName::new(self.locals.fresh(None)))?;
        let vtpe = value.tpe();
        let var = Tree::new(TreeKind::VarRef { name: name.clone(), tpe: vtpe.clone() }, pos.clone());
        let name = LocalIdent { name, pos: pos.clone() };
        let def = TreeKind::VarDef { name, original_name: None, vtpe, mutable: false, rhs: Box::new(value) };
        Ok((Tree::new(def, pos.clone()), var))
    }
}

/// Calls the `BoxesRunTime` method of `comparator` on `lhs` and `rhs`.
fn boxes_run_time_equals(comparator: Comparator, lhs: Tree, rhs: Tree, pos: &Position) -> Result<Tree> {
    let class = |name: &str| Erased::Class(name.to_owned());
    let (name, params) = match comparator {
        Comparator::NumNum => ("equalsNumNum", [NUMBER, NUMBER]),
        Comparator::NumChar => ("equalsNumChar", [NUMBER, "java.lang.Character"]),
        Comparator::NumObject => ("equalsNumObject", [NUMBER, tasty::defn::OBJECT]),
        Comparator::Objects => (nme::EQUALS, [tasty::defn::OBJECT, tasty::defn::OBJECT]),
    };
    let params = params.map(class);
    let result = Erased::Prim(&tasty::defn::PrimitiveClass::BOOLEAN);
    let method = StaticMethod { class: BOXES_RUN_TIME, name, params: &params, result: &result };
    method.apply(vec![lhs, rhs], pos)
}

/// A static method of a runtime class, by its erased signature.
pub struct StaticMethod<'s> {
    pub class: &'s str,
    pub name: &'s str,
    pub params: &'s [Erased],
    pub result: &'s Erased,
}

impl StaticMethod<'_> {
    /// Calls the method with `args` (dotty's `genApplyStatic`).
    pub fn apply(&self, args: Vec<Tree>, pos: &Position) -> Result<Tree> {
        let params = self.params.iter().map(type_ref).collect::<Result<Vec<_>>>()?;
        let simple = ir(SimpleMethodName::new(self.name))?;
        let method = ir(MethodName::new(simple, params, type_ref(self.result)?))?;
        let method = MethodIdent { name: method, pos: pos.clone() };
        let class_name = ir(ClassName::new(self.class))?;
        let tpe = ir_type(self.result)?;
        let kind = TreeKind::ApplyStatic { flags: ApplyFlags::default(), class_name, method, args, tpe };
        Ok(Tree::new(kind, pos.clone()))
    }
}
