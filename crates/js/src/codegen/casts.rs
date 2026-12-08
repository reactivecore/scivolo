// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Array operations, casts and type tests (dotty's `genArrayOp`, `genNewArray`, `genTypeApply`,
//! `genAsInstanceOf`, `genIsInstanceOf`).

use super::encode::{ir_type, type_ref};
use super::equality::StaticMethod;
use super::{Gen, ir, unsupported};
use lower::Result;
use names::nme;
use sjsir::{
    BinaryOp, ClassName, MethodIdent, MethodName, Position, SimpleMethodName, Tree, TreeKind, Type, TypeRef,
    UnaryOp,
};
use syntax::ast::Span;
use tasty::Erased;
use typer::tpd::{TNodeId, Tree as T};

/// The exception a failed cast to `Null` or `Nothing` throws.
const CLASS_CAST_EXCEPTION: &str = "java.lang.ClassCastException";
/// The class creating arrays of several dimensions.
const REFLECT_ARRAY: &str = "java.lang.reflect.Array";
/// The method of `REFLECT_ARRAY` creating an array of several dimensions.
const NEW_INSTANCE: &str = "newInstance";

impl Gen<'_, '_> {
    /// Generates array operation `name` of `t` on `array` with `args`: `apply`, `update` or
    /// `length` (dotty's `genArrayOp`).
    pub fn gen_array_op(
        &mut self,
        t: TNodeId,
        name: &str,
        array: TNodeId,
        args: &[TNodeId],
        pos: Position,
    ) -> Result<Tree> {
        let Erased::Array(elem) = lower::erased_type(self.l, array) else {
            return unsupported(self.l.tpd.span(t), "an operation on a generic array on Scala.js");
        };
        let tpe = self.ir_type(&elem)?;
        let array = Box::new(self.gen_expr(array)?);
        let mut args = args.iter().map(|&a| self.gen_expr(a)).collect::<Result<Vec<_>>>()?.into_iter();
        let select = |args: &mut std::vec::IntoIter<Tree>| {
            let index = Box::new(args.next().expect("an index"));
            Tree::new(TreeKind::ArraySelect { array: array.clone(), index, tpe: tpe.clone() }, pos.clone())
        };
        Ok(match name {
            nme::APPLY => select(&mut args),
            nme::UPDATE => {
                let lhs = Box::new(select(&mut args));
                Tree::new(TreeKind::Assign { lhs, rhs: Box::new(args.next().expect("a value")) }, pos)
            }
            _ => {
                let checked =
                    Tree::new(TreeKind::UnaryOp { op: UnaryOp::CheckNotNull, lhs: array }, pos.clone());
                Tree::new(TreeKind::UnaryOp { op: UnaryOp::ArrayLength, lhs: Box::new(checked) }, pos)
            }
        })
    }

    /// Generates `Arrays.newArray(elemClass, arrayClass, dims)` `t` (dotty's `genNewArray`): an IR
    /// array of one dimension, else `java.lang.reflect.Array.newInstance(elemClass, dims)`.
    pub fn gen_new_array(&mut self, t: TNodeId, args: &[TNodeId], pos: Position) -> Result<Tree> {
        let span = self.l.tpd.span(t);
        let (&[elem_class, array_class, dims], T::ClassLiteral { tpe }) =
            (args, self.l.tpd.tree(args[1]).clone())
        else {
            return unsupported(span, "`newArray` without class literal on Scala.js");
        };
        let T::SeqLiteral { elems, .. } = *self.l.tpd.tree(dims) else {
            return unsupported(span, "`newArray` without dimensions literal on Scala.js");
        };
        if let &[dim] = self.l.tpd.items(elems) {
            let TypeRef::Array(type_ref) = type_ref(&self.l.u.erase_boxed(tpe))? else {
                return unsupported(self.l.tpd.span(array_class), "`newArray` of a non-array class");
            };
            let length = Box::new(self.gen_expr(dim)?);
            return Ok(Tree::new(TreeKind::NewArray { type_ref, length }, pos));
        }
        let elem_class = self.gen_expr(elem_class)?;
        let dims = self.gen_expr(dims)?;
        let class = Erased::Class(tasty::defn::CLASS.to_owned());
        let params = [class, Erased::Array(Box::new(Erased::Prim(&tasty::defn::PrimitiveClass::INT)))];
        let object = Erased::Class(tasty::defn::OBJECT.to_owned());
        let method =
            StaticMethod { class: REFLECT_ARRAY, name: NEW_INSTANCE, params: &params, result: &object };
        method.apply(vec![elem_class, dims], &pos)
    }

    /// Generates cast or type test `t` (dotty's `genTypeApply`).
    pub fn gen_type_apply(&mut self, t: TNodeId) -> Result<Tree> {
        let pos = self.pos_of(t);
        let T::TypeApply { fun, args } = *self.l.tpd.tree(t) else { unreachable!("a type application") };
        let (T::Select { qualifier, .. }, Some(m)) = (self.l.tpd.tree(fun).clone(), self.l.tpd.sym(fun))
        else {
            return unsupported(self.l.tpd.span(t), "a type application on Scala.js");
        };
        let target = self.l.tpd.tpe(self.l.tpd.items(args)[0]);
        let to = self.l.u.erase_boxed(target);
        let value = self.gen_expr(qualifier)?;
        match self.l.u.symbol(m).name.as_str() {
            nme::AS_INSTANCE_OF => {
                let to = self.ir_type(&to)?;
                let mut value = value;
                match self.retype_link_time_if(qualifier, (&mut value, target), &to) {
                    true => Ok(value),
                    false => self.as_instance_of(value, &to, pos),
                }
            }
            nme::IS_INSTANCE_OF => Ok(self.is_instance_of(value, &to, (self.l.tpd.span(t), pos))?),
            _ => unsupported(self.l.tpd.span(t), "a type application on Scala.js"),
        }
    }

    /// Casts `value` to `to` (dotty's `genAsInstanceOf`).
    pub fn as_instance_of(&mut self, value: Tree, to: &Type, pos: Position) -> Result<Tree> {
        Ok(match to {
            Type::Any => value,
            Type::Null => {
                let null = Tree::new(TreeKind::Null, pos.clone());
                let lhs = Box::new(value);
                let test = Tree::new(
                    TreeKind::BinaryOp { op: BinaryOp::RefEq, lhs, rhs: Box::new(null.clone()) },
                    pos.clone(),
                );
                let thenp = Box::new(null);
                let elsep = Box::new(self.throw_class_cast(&pos)?);
                Tree::new(TreeKind::If { cond: Box::new(test), thenp, elsep, tpe: Type::Null }, pos)
            }
            Type::Nothing => Tree::block(vec![value, self.throw_class_cast(&pos)?], pos),
            to => Tree::new(TreeKind::AsInstanceOf { expr: Box::new(value), tpe: to.clone() }, pos),
        })
    }

    /// Tests whether `value` is an instance of erased type `to` at `at` (dotty's
    /// `genIsInstanceOf`).
    pub fn is_instance_of(&mut self, value: Tree, to: &Erased, (at, pos): (Span, Position)) -> Result<Tree> {
        if let Erased::Class(c) = to
            && self.is_js_type_named(c)
        {
            return self.js_instance_of(value, c, (at, pos));
        }
        Ok(match ir_type(to)? {
            Type::Any => {
                let null = Box::new(Tree::new(TreeKind::Null, pos.clone()));
                Tree::new(TreeKind::BinaryOp { op: BinaryOp::RefNe, lhs: Box::new(value), rhs: null }, pos)
            }
            t => Tree::new(
                TreeKind::IsInstanceOf { expr: Box::new(value), test_type: t.to_non_nullable() },
                pos,
            ),
        })
    }

    /// Throws a new `ClassCastException`.
    fn throw_class_cast(&mut self, pos: &Position) -> Result<Tree> {
        let class_name = ir(ClassName::new(CLASS_CAST_EXCEPTION))?;
        let simple = ir(SimpleMethodName::new(nme::CONSTRUCTOR))?;
        let ctor =
            MethodIdent { name: ir(MethodName::new(simple, Vec::new(), TypeRef::VOID))?, pos: pos.clone() };
        let new = Tree::new(TreeKind::New { class_name, ctor, args: Vec::new() }, pos.clone());
        Ok(Tree::new(TreeKind::UnaryOp { op: UnaryOp::Throw, lhs: Box::new(new) }, pos.clone()))
    }
}

/// Converts `value` of type `from` to primitive type `to` (dotty's `genConversion`).
pub fn conversion(from: &Type, to: &Type, value: Tree, pos: &Position) -> Tree {
    use UnaryOp::*;
    if from == to || *from == Type::Nothing || *from == Type::Boolean || *to == Type::Boolean {
        return value;
    }
    let un = |op, v: Tree| Tree::new(TreeKind::UnaryOp { op, lhs: Box::new(v) }, pos.clone());
    let int_value = |v: Tree| match from {
        Type::Char => un(CharToInt, v),
        Type::Byte => un(ByteToInt, v),
        Type::Short => un(ShortToInt, v),
        Type::Long => un(LongToInt, v),
        Type::Float => un(DoubleToInt, un(FloatToDouble, v)),
        Type::Double => un(DoubleToInt, v),
        _ => v,
    };
    let double_value = |v: Tree| match from {
        Type::Double => v,
        Type::Float => un(FloatToDouble, v),
        Type::Long => un(LongToDouble, v),
        _ => un(IntToDouble, int_value(v)),
    };
    match to {
        Type::Char => un(IntToChar, int_value(value)),
        Type::Byte => un(IntToByte, int_value(value)),
        Type::Short => un(IntToShort, int_value(value)),
        Type::Int => int_value(value),
        Type::Long if matches!(from, Type::Float | Type::Double) => un(DoubleToLong, double_value(value)),
        Type::Long => un(IntToLong, int_value(value)),
        Type::Float if *from == Type::Long => un(LongToFloat, value),
        Type::Float => un(DoubleToFloat, double_value(value)),
        Type::Double => double_value(value),
        _ => value,
    }
}
