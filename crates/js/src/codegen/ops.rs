// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//   compiler/src/dotty/tools/backend/sjs/JSPrimitives.scala
//   compiler/src/dotty/tools/backend/ScalaPrimitives.scala
//! Primitive operations: arithmetic, comparisons, logic, string concatenation, array
//! operations, coercions, `throw` and boxing (dotty's `genPrimitiveOp`, `genSimpleUnaryOp`,
//! `genSimpleBinaryOp`).

use super::casts::conversion;
use super::{Gen, unsupported};
use lower::Known;
use lower::Result;
use lower::backend::primitives::{Prim, scala_primitive};
use names::nme;
use sjsir::{BinaryOp, Position, Tree, TreeKind, Type, UnaryOp};
use typer::tpd::{TNodeId, Tree as T};

/// What a primitive call does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Primitive {
    /// An arithmetic, logical or comparison operation, by its method name.
    Simple,
    Concat,
    Array,
    Coercion,
    Throw,
    Box,
    Unbox,
    Synchronized,
    Hash,
    NewArray,
    /// `Selectable.selectDynamic` if `true`, else `Selectable.applyDynamic`.
    Reflective(bool),
}

/// The class of the module whose `newArray` creates arrays.
const ARRAYS_MODULE: &str = "scala.runtime.Arrays$";

impl Gen<'_, '_> {
    /// Generates call `t` if it is a primitive operation; `None` for another call.
    pub fn gen_primitive(&mut self, t: TNodeId, stat: bool) -> Result<Option<Tree>> {
        let T::Apply { fun, args } = *self.l.tpd.tree(t) else { return Ok(None) };
        let fun = self.called_fun(fun);
        let Some(m) = self.l.tpd.sym(fun) else { return Ok(None) };
        let Some(kind) = self.primitive_kind(m) else { return Ok(None) };
        let args = self.l.tpd.items(args).to_vec();
        let pos = self.pos_of(t);
        let receiver = match *self.l.tpd.tree(fun) {
            T::Select { qualifier, .. } => Some(qualifier),
            _ => None,
        };
        let name = self.l.u.symbol(m).name.clone();
        let receiver_or_refuse = |g: &mut Self| match receiver {
            Some(r) => Ok(r),
            None => unsupported(g.l.tpd.span(t), format!("primitive `{name}` without receiver on Scala.js")),
        };
        Ok(Some(match kind {
            Primitive::Simple => {
                let r = receiver_or_refuse(self)?;
                match &args[..] {
                    [] => self.gen_unary_op(t, &name, r, pos)?,
                    &[rhs] => self.gen_binary_op(t, &name, (r, rhs), pos)?,
                    _ => {
                        return unsupported(self.l.tpd.span(t), "a primitive operation of several arguments");
                    }
                }
            }
            Primitive::Concat => {
                let r = receiver_or_refuse(self)?;
                let (lhs, rhs) = (Box::new(self.gen_expr(r)?), Box::new(self.gen_expr(args[0])?));
                Tree::new(TreeKind::BinaryOp { op: BinaryOp::StringConcat, lhs, rhs }, pos)
            }
            Primitive::Array => {
                let r = receiver_or_refuse(self)?;
                self.gen_array_op(t, &name, r, &args, pos)?
            }
            Primitive::Coercion => {
                let r = receiver_or_refuse(self)?;
                let value = self.gen_expr(r)?;
                let to = self.tree_type(t)?;
                conversion(&value.tpe(), &to, value, &pos)
            }
            Primitive::Throw => self.gen_throw(args[0], pos)?,
            Primitive::Box => self.gen_expr(args[0])?,
            Primitive::Unbox => {
                let tpe = self.tree_type(t)?;
                let expr = Box::new(self.gen_expr(args[0])?);
                Tree::new(TreeKind::AsInstanceOf { expr, tpe }, pos)
            }
            Primitive::Synchronized => {
                let r = receiver_or_refuse(self)?;
                self.gen_synchronized(r, args[0], stat, pos)?
            }
            Primitive::NewArray => self.gen_new_array(t, &args, pos)?,
            Primitive::Reflective(select) => {
                let r = receiver_or_refuse(self)?;
                self.gen_reflective_call(t, r, &args, select, pos)?
            }
            Primitive::Hash => {
                let r = receiver_or_refuse(self)?;
                self.gen_hash(r, pos)?
            }
        }))
    }

    /// Classifies method `m` if its calls are primitive.
    fn primitive_kind(&mut self, m: tasty::SymbolId) -> Option<Primitive> {
        if let Some(prim) = scala_primitive(self.l, m) {
            return Some(match prim {
                Prim::Operation | Prim::Equality => Primitive::Simple,
                Prim::Coercion => Primitive::Coercion,
                Prim::Concat => Primitive::Concat,
                Prim::Hash => Primitive::Hash,
                Prim::Synchronized => Primitive::Synchronized,
                Prim::Box => Primitive::Box,
                Prim::Unbox => Primitive::Unbox,
            });
        }
        let owner = self.l.u.symbol(m).owner?;
        let name = self.l.u.symbol(m).name.clone();
        let array_op = [nme::APPLY, nme::UPDATE, nme::LENGTH].contains(&name.as_str());
        match name.as_str() {
            nme::NEW_ARRAY if self.l.u.full_name(owner) == ARRAYS_MODULE => Some(Primitive::NewArray),
            _ if array_op && self.l.is_known(owner, Known::Array) => Some(Primitive::Array),
            nme::THROW if self.l.u.symbol(owner).name == nme::OPS_PACKAGE => Some(Primitive::Throw),
            nme::SELECT_DYNAMIC | nme::APPLY_DYNAMIC
                if self.l.is_known(owner, Known::ReflectiveSelectable) =>
            {
                Some(Primitive::Reflective(name == nme::SELECT_DYNAMIC))
            }
            _ => None,
        }
    }

    /// Generates unary operation `name` of `t` on `arg` (dotty's `genSimpleUnaryOp`).
    fn gen_unary_op(&mut self, t: TNodeId, name: &str, arg: TNodeId, pos: Position) -> Result<Tree> {
        let result = self.tree_type(t)?;
        let value = self.gen_expr(arg)?;
        let value = conversion(&value.tpe(), &result, value, &pos);
        let binary = |op, lhs: TreeKind| {
            let lhs = Box::new(Tree::new(lhs, pos.clone()));
            Tree::new(TreeKind::BinaryOp { op, lhs, rhs: Box::new(value.clone()) }, pos.clone())
        };
        Ok(match (name, &result) {
            (nme::UNARY_PLUS, _) => value,
            (nme::UNARY_MINUS, Type::Int) => binary(BinaryOp::IntSub, TreeKind::IntLiteral(0)),
            (nme::UNARY_MINUS, Type::Long) => binary(BinaryOp::LongSub, TreeKind::LongLiteral(0)),
            (nme::UNARY_MINUS, Type::Float) => binary(BinaryOp::FloatMul, TreeKind::FloatLiteral(-1.0)),
            (nme::UNARY_MINUS, Type::Double) => binary(BinaryOp::DoubleMul, TreeKind::DoubleLiteral(-1.0)),
            (nme::UNARY_TILDE, Type::Int) => binary(BinaryOp::IntXor, TreeKind::IntLiteral(-1)),
            (nme::UNARY_TILDE, Type::Long) => binary(BinaryOp::LongXor, TreeKind::LongLiteral(-1)),
            (nme::UNARY_NOT, _) => {
                Tree::new(TreeKind::UnaryOp { op: UnaryOp::BooleanNot, lhs: Box::new(value) }, pos.clone())
            }
            _ => return unsupported(self.l.tpd.span(t), format!("the primitive operation {name}")),
        })
    }
}
