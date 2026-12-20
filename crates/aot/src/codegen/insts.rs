//! The translation of one instruction.

use super::body::FnBuilder;
use super::unwind::may_throw;
use crate::R;
use cranelift_codegen::ir::{InstBuilder, TrapCode};
use nir::Inst;

impl FnBuilder<'_, '_> {
    /// Translates one instruction; `true` when it ends the block.
    pub fn inst(&mut self, inst: &Inst) -> R<bool> {
        match inst {
            Inst::Let { id, op, unwind, .. } => {
                if let Some(instance) = self.loaded_module(op)? {
                    self.vals.insert(id.0, instance);
                    self.non_null.insert(id.0);
                    return Ok(false);
                }
                self.unwind = unwind.clone();
                if let Some(v) = self.op(id.0, op)? {
                    self.vals.insert(id.0, v);
                }
                if may_throw(&self.reach.world.pool, &self.decls.facts, op) {
                    self.after_call(unwind)?;
                }
                self.learn(id.0, op)?;
                return Ok(false);
            }
            Inst::Throw(v, unwind) => self.throw(*v, unwind)?,
            Inst::Ret(v) => {
                let ret = self.b.func.signature.returns.first().map(|r| r.value_type);
                let args = match (ret, self.ret_ty) {
                    (Some(_), Some(ty)) => self.flat_arg(*v, ty)?,
                    (Some(t), None) => vec![self.arg(*v, t)?],
                    (None, _) => vec![],
                };
                if self.release_fence {
                    self.fence(nir::MemoryOrder::Release);
                }
                self.b.ins().return_(&args);
            }
            Inst::Jump(next) => self.jump(next)?,
            Inst::If(c, then, els) => {
                if let (Some(flow), nir::Val::Local(c, _)) = (&mut self.flow, self.reach.world.pool.val(*c)) {
                    flow.branch(c.0, then, els);
                }
                if !self.select(*c, then, els)? {
                    self.branch(*c, then, els)?
                }
            }
            Inst::Switch(scrut, default, cases) => self.switch(*scrut, default, cases)?,
            Inst::Unreachable(_) => {
                self.b.ins().trap(TrapCode::unwrap_user(1));
            }
            Inst::LinktimeIf(cond, then, els) => {
                let taken = self.decls.linktime.decide(self.reach.world, cond)?;
                self.jump(if taken { then } else { els })?;
            }
            Inst::Label(..) => {
                return Err(format!("instruction not supported yet: {inst:?}"));
            }
        }
        Ok(true)
    }
}
