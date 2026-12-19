//! What the operations of a function say about the objects they read.

use super::super::body::FnBuilder;
use super::Fact;
use crate::R;
use cranelift_codegen::ir::Value;
use nir::{Comp, Op, Val, ValId};

impl FnBuilder<'_, '_> {
    /// The instance `op` loads if it loads a module that is loaded already.
    pub fn loaded_module(&mut self, op: &Op) -> R<Option<Value>> {
        let (Op::Module(g), Some(flow)) = (op, &self.flow) else { return Ok(None) };
        let cls = self.reach.link(*g)?;
        Ok(flow.module(cls))
    }

    /// Records what is known once `op`, whose result is local `id`, is done: a module is loaded, the
    /// operand of a cast is null or of its class, and what `isInstanceOf` or a comparison with null
    /// says where its result is true or false.
    pub fn learn(&mut self, id: u64, op: &Op) -> R<()> {
        if self.flow.is_none() {
            return Ok(());
        }
        let pool = &self.reach.world.pool;
        let local = |v: ValId| if let Val::Local(l, _) = pool.val(v) { Some(l.0) } else { None };
        match *op {
            Op::Module(g) => {
                let cls = self.reach.link(g)?;
                let instance = self.vals[&id];
                self.flow.iter_mut().for_each(|flow| flow.loaded(cls, instance));
            }
            Op::As { ty, obj } => {
                let (of, cls) = (local(obj), self.reach.class_of_type(ty)?);
                let non_null = !self.may_be_null(obj);
                let (Some(flow), Some(of)) = (&mut self.flow, of) else { return Ok(()) };
                flow.same(id, of);
                if let Some(cls) = cls {
                    flow.learn(Fact::Fits(id, cls));
                }
                if non_null {
                    self.non_null.insert(id);
                }
            }
            Op::Is { ty, obj } => {
                let (of, cls) = (local(obj), self.reach.class_of_type(ty)?);
                let (Some(flow), Some(of), Some(cls)) = (&mut self.flow, of, cls) else { return Ok(()) };
                flow.test(id, &[Fact::NonNull(of), Fact::Fits(of, cls)], true);
            }
            Op::Comp { comp: comp @ (Comp::Ieq | Comp::Ine), l, r, .. } => {
                let null = |v: ValId| matches!(pool.val(v), Val::Null);
                let of = if null(r) { local(l) } else { local(r).filter(|_| null(l)) };
                let (Some(flow), Some(of)) = (&mut self.flow, of) else { return Ok(()) };
                flow.test(id, &[Fact::NonNull(of)], matches!(comp, Comp::Ine));
            }
            _ => {}
        }
        Ok(())
    }
}
