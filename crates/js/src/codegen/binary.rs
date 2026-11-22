// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Binary primitive operations (dotty's `genSimpleBinaryOp`).

use super::casts::conversion;
use super::{Gen, unsupported};
use lower::Result;
use names::nme;
use sjsir::{BinaryOp, Position, Tree, TreeKind, Type};
use typer::tpd::TNodeId;

/// Determines the type both operands of a non-shift operation are converted to.
fn operation_type(l: &Type, r: &Type) -> Type {
    let int_like = |t: &Type| matches!(t, Type::Int | Type::Byte | Type::Short | Type::Char);
    let either = |t: Type| *l == t || *r == t;
    if either(Type::Double) {
        Type::Double
    } else if either(Type::Float) {
        Type::Float
    } else if either(Type::Long) {
        Type::Long
    } else if int_like(l) || int_like(r) {
        Type::Int
    } else if either(Type::Boolean) {
        Type::Boolean
    } else {
        Type::Any
    }
}

/// Selects the IR operation of method `name` on operands of type `op_type`, and whether it
/// compares floats as doubles.
fn ir_op(name: &str, op_type: &Type) -> Option<(BinaryOp, bool)> {
    use BinaryOp::*;
    let op = match (op_type, name) {
        (Type::Int, n) => match n {
            nme::ADD => IntAdd,
            nme::MINUS => IntSub,
            nme::MUL => IntMul,
            nme::DIV => IntDiv,
            nme::MOD => IntRem,
            nme::OR => IntOr,
            nme::AND => IntAnd,
            nme::XOR => IntXor,
            nme::LSL => IntShl,
            nme::LSR => IntLShr,
            nme::ASR => IntAShr,
            nme::EQ => IntEq,
            nme::NE => IntNe,
            nme::LT => IntLt,
            nme::LE => IntLe,
            nme::GT => IntGt,
            nme::GE => IntGe,
            _ => return None,
        },
        (Type::Long, n) => match n {
            nme::ADD => LongAdd,
            nme::MINUS => LongSub,
            nme::MUL => LongMul,
            nme::DIV => LongDiv,
            nme::MOD => LongRem,
            nme::OR => LongOr,
            nme::AND => LongAnd,
            nme::XOR => LongXor,
            nme::LSL => LongShl,
            nme::LSR => LongLShr,
            nme::ASR => LongAShr,
            nme::EQ => LongEq,
            nme::NE => LongNe,
            nme::LT => LongLt,
            nme::LE => LongLe,
            nme::GT => LongGt,
            nme::GE => LongGe,
            _ => return None,
        },
        (Type::Float | Type::Double, n) => {
            let float = *op_type == Type::Float;
            let arithmetic = match (n, float) {
                (nme::ADD, true) => Some(FloatAdd),
                (nme::MINUS, true) => Some(FloatSub),
                (nme::MUL, true) => Some(FloatMul),
                (nme::DIV, true) => Some(FloatDiv),
                (nme::MOD, true) => Some(FloatRem),
                (nme::ADD, false) => Some(DoubleAdd),
                (nme::MINUS, false) => Some(DoubleSub),
                (nme::MUL, false) => Some(DoubleMul),
                (nme::DIV, false) => Some(DoubleDiv),
                (nme::MOD, false) => Some(DoubleRem),
                _ => None,
            };
            if let Some(op) = arithmetic {
                return Some((op, false));
            }
            let comparison = match n {
                nme::EQ => DoubleEq,
                nme::NE => DoubleNe,
                nme::LT => DoubleLt,
                nme::LE => DoubleLe,
                nme::GT => DoubleGt,
                nme::GE => DoubleGe,
                _ => return None,
            };
            return Some((comparison, float));
        }
        (Type::Boolean, n) => match n {
            nme::EQ => BooleanEq,
            nme::NE | nme::XOR => BooleanNe,
            nme::OR => BooleanOr,
            nme::AND => BooleanAnd,
            _ => return None,
        },
        (_, nme::REF_EQ) => RefEq,
        (_, nme::REF_NE) => RefNe,
        _ => return None,
    };
    Some((op, false))
}

impl Gen<'_, '_> {
    /// Generates binary operation `name` of `t` on `lhs` and `rhs` (dotty's
    /// `genSimpleBinaryOp`): `&&` and `||` as conditionals, floats compared as doubles.
    pub fn gen_binary_op(
        &mut self,
        t: TNodeId,
        name: &str,
        (lhs, rhs): (TNodeId, TNodeId),
        pos: Position,
    ) -> Result<Tree> {
        let (lhs_type, rhs_type) = (self.tree_type(lhs)?, self.tree_type(rhs)?);
        let shift = matches!(name, nme::LSL | nme::LSR | nme::ASR);
        let op_type = match shift {
            true if lhs_type == Type::Long => Type::Long,
            true => Type::Int,
            false => operation_type(&lhs_type, &rhs_type),
        };
        let l = self.gen_expr(lhs)?;
        let l = if op_type == Type::Any { l } else { conversion(&l.tpe(), &op_type, l, &pos) };
        let r = self.gen_expr(rhs)?;
        let r_type = if shift { Type::Int } else { op_type.clone() };
        let r = if op_type == Type::Any { r } else { conversion(&r.tpe(), &r_type, r, &pos) };
        let boolean = |b: bool| Tree::new(TreeKind::BooleanLiteral(b), pos.clone());
        let cond = |c: Tree, thenp: Tree, elsep: Tree| {
            let (cond, thenp, elsep) = (Box::new(c), Box::new(thenp), Box::new(elsep));
            Tree::new(TreeKind::If { cond, thenp, elsep, tpe: Type::Boolean }, pos.clone())
        };
        match name {
            _ if op_type == Type::Any && matches!(name, nme::EQ | nme::NE) => {
                return self.gen_universal_equality((lhs, rhs), (l, r), name == nme::NE, pos);
            }
            nme::ZOR => return Ok(cond(l, boolean(true), r)),
            nme::ZAND => return Ok(cond(l, r, boolean(false))),
            _ => {}
        }
        let Some((op, as_doubles)) = ir_op(name, &op_type) else {
            return unsupported(self.l.tpd.span(t), format!("the primitive operation {name}"));
        };
        let (l, r) = match as_doubles {
            true => (
                conversion(&Type::Float, &Type::Double, l, &pos),
                conversion(&Type::Float, &Type::Double, r, &pos),
            ),
            false => (l, r),
        };
        Ok(Tree::new(TreeKind::BinaryOp { op, lhs: Box::new(l), rhs: Box::new(r) }, pos))
    }
}
