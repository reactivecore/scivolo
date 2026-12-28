// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/jvm/BCodeBodyBuilder.scala
//! Operations of the primitive classes (dotty's `genPrimitiveOp`, `genArithmeticOp`).

use super::body::{Body, Operand};
use super::cond::{Test, kind};
use super::conversions::convert;
use super::descriptors::NOTHING;
use super::{Gen, unsupported};
use classfile::{
    GOTO, IADD, IAND, ICONST_0, ICONST_1, ICONST_M1, IDIV, IMUL, INEG, IOR, IREM, ISHL, ISHR, ISUB, IUSHR,
    IXOR, Kind,
};
use lower::Result;
use lower::backend::primitives::{Prim, scala_primitive};
use names::nme;
use syntax::ast::constant::Constant;
use typer::tpd::{TNodeId, Tree};

impl Gen<'_, '_> {
    /// The name, receiver and arguments of `t` if it calls an operation or conversion of a
    /// primitive class, or `eq`, `ne`, `==` or `!=` of `Any`; not string concatenation.
    pub fn primitive_call(&mut self, t: TNodeId) -> Option<(String, TNodeId, Vec<TNodeId>)> {
        let Tree::Apply { fun, args } = *self.l.tpd.tree(t) else { return None };
        let Tree::Select { qualifier, .. } = *self.l.tpd.tree(fun) else { return None };
        let m = self.l.tpd.sym(fun)?;
        let primitive = scala_primitive(self.l, m)?;
        if !matches!(primitive, Prim::Operation | Prim::Coercion | Prim::Equality) {
            return None;
        }
        let name = self.l.u.symbol(m).name.clone();
        Some((name, qualifier, self.l.tpd.items(args).to_vec()))
    }

    /// The kind both operands of a binary operation are converted to (dotty's `maxType`).
    pub fn operation_kind(&mut self, left: TNodeId, right: TNodeId) -> Kind {
        let [l, r] = [left, right].map(|t| match self.desc_of(t) == NOTHING {
            true => Kind::Int,
            false => self.kind_of(t),
        });
        [Kind::Reference, Kind::Double, Kind::Float, Kind::Long]
            .into_iter()
            .find(|&k| l == k || r == k)
            .unwrap_or(Kind::Int)
    }

    /// Determines the kind of `t`'s erased type in operations.
    pub fn kind_of(&mut self, t: TNodeId) -> Kind {
        kind(&lower::erased_type(self.l, t))
    }

    /// Loads `t` converted to kind `to`; a value of type `Nothing` is thrown.
    pub fn operand(&mut self, b: &mut Body, t: TNodeId, to: Kind) -> Result<()> {
        if self.desc_of(t) == NOTHING {
            return self.expr_as(b, t, to.slots());
        }
        let at = b.code.stack();
        match (self.l.tpd.tree(t), to) {
            (&Tree::Literal { value: Constant::Int(v) }, Kind::Long) => {
                b.code.long(b.pool, v.into());
                b.operand(at, 2, Operand::Desc("J"));
            }
            (&Tree::Literal { value: Constant::Float(v) }, Kind::Double) => {
                b.code.double(b.pool, v.into());
                b.operand(at, 2, Operand::Desc("D"));
            }
            _ => {
                self.expr(b, t)?;
                let from = Kind::of(&self.desc_of(t));
                match b.code.live() {
                    true => convert(b, from, to),
                    false => {
                        b.code.set_stack(at + to.slots());
                        b.operand(at, to.slots(), Operand::Desc(to.descriptor()));
                    }
                }
            }
        }
        Ok(())
    }

    /// Call `t` of a primitive operation; `None` for another call.
    pub fn primitive(&mut self, b: &mut Body, t: TNodeId) -> Result<Option<i32>> {
        let Some((name, receiver, args)) = self.primitive_call(t) else { return Ok(None) };
        let result = self.desc_of(t);
        let to = Kind::of(&result);
        if name.starts_with("to") {
            return self.conversion(b, &name, receiver, &args, to);
        }
        let logical =
            matches!(name.as_str(), nme::UNARY_NOT | nme::ZAND | nme::ZOR) || Test::of(&name).is_some();
        match (name.as_str(), &args[..]) {
            _ if logical => {
                let (success, failure, after) = (b.code.new_label(), b.code.new_label(), b.code.new_label());
                self.cond(b, t, success, failure, success)?;
                b.code.place(success);
                b.code.insn(ICONST_1);
                b.code.jump(GOTO, after);
                b.code.place(failure);
                b.code.set_stack(b.code.stack() - 1);
                b.code.insn(ICONST_0);
                b.code.place(after);
            }
            (nme::UNARY_MINUS | nme::UNARY_TILDE, []) if to.numeric_offset().is_none() => {
                return unsupported(self.l.tpd.span(t), format!("the primitive operation {name}"));
            }
            (nme::UNARY_PLUS, []) => self.operand(b, receiver, to)?,
            (nme::UNARY_MINUS, []) => {
                self.operand(b, receiver, to)?;
                b.code.insn(INEG + to.offset());
            }
            (nme::UNARY_TILDE, []) => {
                self.operand(b, receiver, to)?;
                match to {
                    Kind::Long => b.code.long(b.pool, -1),
                    _ => b.code.insn(ICONST_M1),
                }
                b.code.insn(IXOR + to.offset());
            }
            (op, &[right]) => {
                let shift = matches!(op, nme::LSL | nme::ASR | nme::LSR);
                let opk = match shift {
                    true if self.kind_of(receiver) == Kind::Long => Kind::Long,
                    true => Kind::Int,
                    false => self.operation_kind(receiver, right),
                };
                self.operand(b, receiver, opk)?;
                self.operand(b, right, if shift { Kind::Int } else { opk })?;
                let base = match op {
                    nme::ADD => IADD,
                    nme::MINUS => ISUB,
                    nme::MUL => IMUL,
                    nme::DIV => IDIV,
                    nme::MOD => IREM,
                    nme::LSL => ISHL,
                    nme::ASR => ISHR,
                    nme::LSR => IUSHR,
                    nme::AND => IAND,
                    nme::OR => IOR,
                    nme::XOR => IXOR,
                    _ => return unsupported(self.l.tpd.span(t), format!("the primitive operation {name}")),
                };
                if opk == Kind::Reference || base >= ISHL && matches!(opk, Kind::Float | Kind::Double) {
                    return unsupported(self.l.tpd.span(t), "bit operations on floats");
                }
                b.code.insn(base + opk.offset());
                self.line(b, t);
                convert(b, opk, to);
            }
            _ => return unsupported(self.l.tpd.span(t), format!("the primitive operation {name}")),
        }
        if name.starts_with(nme::UNARY_PREFIX) && name != nme::UNARY_NOT {
            self.line(b, t);
        }
        Ok(Some(classfile::value_slots(&result)))
    }
}
