//! Operations: arithmetic, comparisons and conversions; calls are in `calls`, objects in `objects`.

use super::body::FnBuilder;
use crate::R;
use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::{InstBuilder, MemFlagsData, Value, types};
use cranelift_module::Module;
use nir::{Bin, Comp, Conv, Op, Val};

impl FnBuilder<'_, '_> {
    /// Translates `op`, the operation of local `id`; its value, if any.
    pub fn op(&mut self, id: u64, op: &Op) -> R<Option<Value>> {
        Ok(Some(match op {
            Op::Call { ptr, args, .. } if self.with_overflow(id, *ptr, args)? => return Ok(None),
            Op::Call { ty, ptr, args } => match self.special_call(*ptr, args)? {
                Some(v) => v,
                None => return self.call(id, *ty, *ptr, args),
            },
            Op::Extract { aggr, indexes } => self.extract(*aggr, indexes)?,
            Op::Insert { aggr, value, indexes } => {
                self.insert(id, *aggr, *value, indexes)?;
                return Ok(None);
            }
            Op::Copy(v) if self.holds_aggregate(*v) => {
                let parts = self.parts(*v)?;
                self.pairs.insert(id, parts);
                return Ok(None);
            }
            Op::Bin { bin, l, r, .. } => {
                let nonzero = match *self.reach.world.pool.val(*r) {
                    Val::Int(x) => x != 0,
                    Val::Long(x) => x != 0,
                    _ => false,
                };
                let (l, r) = (self.val(*l)?, self.val(*r)?);
                self.bin(*bin, l, r, nonzero)?
            }
            Op::Comp { comp, ty, l, r } => {
                let (l, r) = self.comp_operands(*l, *r, *ty)?;
                match comp_cc(*comp) {
                    Ok(cc) => self.b.ins().icmp(cc, l, r),
                    Err(cc) => self.b.ins().fcmp(cc, l, r),
                }
            }
            Op::Conv { conv, ty, value } => {
                let v = self.val(*value)?;
                let to = self.ty(*ty)?;
                self.conv(*conv, v, to)?
            }
            Op::Copy(v) => self.val(*v)?,
            op => return self.memory_op(id, op),
        }))
    }

    /// `l bin r`; `nonzero` when `r` is a constant other than zero.
    fn bin(&mut self, bin: Bin, l: Value, r: Value, nonzero: bool) -> R<Value> {
        let ins = self.b.ins();
        Ok(match bin {
            Bin::Iadd => ins.iadd(l, r),
            Bin::Isub => ins.isub(l, r),
            Bin::Imul => ins.imul(l, r),
            Bin::Fadd => ins.fadd(l, r),
            Bin::Fsub => ins.fsub(l, r),
            Bin::Fmul => ins.fmul(l, r),
            Bin::Fdiv => ins.fdiv(l, r),
            Bin::Shl => ins.ishl(l, r),
            Bin::Lshr => ins.ushr(l, r),
            Bin::Ashr => ins.sshr(l, r),
            Bin::And => ins.band(l, r),
            Bin::Or => ins.bor(l, r),
            Bin::Xor => ins.bxor(l, r),
            Bin::Sdiv | Bin::Srem | Bin::Udiv | Bin::Urem => return self.div(bin, l, r, nonzero),
            Bin::Frem => return self.frem(l, r),
        })
    }

    /// The floating-point remainder of `l / r`, through C's `fmod`.
    fn frem(&mut self, l: Value, r: Value) -> R<Value> {
        let t = self.b.func.dfg.value_type(l);
        let name = if t == types::F32 { "scivolo_aot_frem_f32" } else { "scivolo_aot_frem_f64" };
        let f = self.decls.import(self.module, name, &[t, t], Some(t))?;
        let fref = self.module.declare_func_in_func(f, self.b.func);
        let call = self.b.ins().call(fref, &[l, r]);
        Ok(self.b.inst_results(call)[0])
    }

    /// Division and remainder; division by zero throws, `MIN / -1` wraps.
    fn div(&mut self, bin: Bin, l: Value, r: Value, nonzero: bool) -> R<Value> {
        if !nonzero {
            let ok = self.b.ins().icmp_imm_s(IntCC::NotEqual, r, 0);
            self.check(ok, super::checks::DIVISION_BY_ZERO, &[])?;
        }
        Ok(match bin {
            Bin::Udiv => self.b.ins().udiv(l, r),
            Bin::Urem => self.b.ins().urem(l, r),
            _ => {
                let t = self.b.func.dfg.value_type(r);
                let minus_one = self.b.ins().icmp_imm_s(IntCC::Equal, r, -1);
                let one = self.b.ins().iconst(t, 1);
                let safe = self.b.ins().select(minus_one, one, r);
                let (q, special) = if bin == Bin::Sdiv {
                    (self.b.ins().sdiv(l, safe), self.b.ins().ineg(l))
                } else {
                    (self.b.ins().srem(l, safe), self.b.ins().iconst(t, 0))
                };
                self.b.ins().select(minus_one, special, q)
            }
        })
    }

    fn conv(&mut self, conv: Conv, v: Value, to: types::Type) -> R<Value> {
        let from = self.b.func.dfg.value_type(v);
        let ins = self.b.ins();
        Ok(match conv {
            Conv::Sext | Conv::SSizeCast if to.bits() > from.bits() => ins.sextend(to, v),
            Conv::Zext | Conv::ZSizeCast if to.bits() > from.bits() => ins.uextend(to, v),
            Conv::Trunc | Conv::Sext | Conv::SSizeCast | Conv::Zext | Conv::ZSizeCast => {
                if to.bits() < from.bits() { ins.ireduce(to, v) } else { v }
            }
            Conv::Fptrunc => ins.fdemote(to, v),
            Conv::Fpext => ins.fpromote(to, v),
            Conv::Fptoui if to.bits() >= 32 => ins.fcvt_to_uint_sat(to, v),
            Conv::Fptosi if to.bits() >= 32 => ins.fcvt_to_sint_sat(to, v),
            Conv::Uitofp => ins.fcvt_from_uint(to, v),
            Conv::Sitofp => ins.fcvt_from_sint(to, v),
            Conv::Ptrtoint | Conv::Inttoptr | Conv::Bitcast if from == to => v,
            Conv::Ptrtoint | Conv::Inttoptr | Conv::Bitcast if from.is_int() && to.is_int() => {
                if to.bits() > from.bits() { ins.uextend(to, v) } else { ins.ireduce(to, v) }
            }
            Conv::Bitcast if from.bits() == to.bits() => ins.bitcast(to, MemFlagsData::new(), v),
            conv => return Err(format!("conversion not supported yet: {conv:?} {from} to {to}")),
        })
    }
}

/// The condition code of `comp`: integer, or floating point as the error side.
fn comp_cc(comp: Comp) -> Result<IntCC, FloatCC> {
    Ok(match comp {
        Comp::Ieq => IntCC::Equal,
        Comp::Ine => IntCC::NotEqual,
        Comp::Ugt => IntCC::UnsignedGreaterThan,
        Comp::Uge => IntCC::UnsignedGreaterThanOrEqual,
        Comp::Ult => IntCC::UnsignedLessThan,
        Comp::Ule => IntCC::UnsignedLessThanOrEqual,
        Comp::Sgt => IntCC::SignedGreaterThan,
        Comp::Sge => IntCC::SignedGreaterThanOrEqual,
        Comp::Slt => IntCC::SignedLessThan,
        Comp::Sle => IntCC::SignedLessThanOrEqual,
        Comp::Feq => return Err(FloatCC::Equal),
        Comp::Fne => return Err(FloatCC::NotEqual),
        Comp::Fgt => return Err(FloatCC::GreaterThan),
        Comp::Fge => return Err(FloatCC::GreaterThanOrEqual),
        Comp::Flt => return Err(FloatCC::LessThan),
        Comp::Fle => return Err(FloatCC::LessThanOrEqual),
    })
}
