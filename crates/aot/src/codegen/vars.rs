//! The `var`s of a method: in a register, or in a slot of the frame that each assignment
//! overwrites. Unoptimized code keeps objects in slots, as the collector scans the stack and would
//! keep what a register held before the assignment.

use super::body::FnBuilder;
use crate::R;
use cranelift_codegen::ir::{InstBuilder, MemFlagsData, Value};
use nir::{Op, Type, TypeId, Val, ValId};
use vm::{align_of, size_of};

impl FnBuilder<'_, '_> {
    /// Translates `op`, of local `id`: the declaration of a `var`, or the load or store of one that
    /// holds no aggregate; gives its value, if it has one.
    pub fn var_op(&mut self, id: u64, op: &Op) -> R<Option<Value>> {
        Ok(match *op {
            Op::Var(ty) if self.in_register(ty) => {
                let t = self.ty(ty)?;
                let var = self.b.declare_var(t);
                self.var_types.insert(id, ty);
                self.vars.insert(id, var);
                None
            }
            Op::Var(ty) => {
                let pool = &self.reach.world.pool;
                let (size, align) = (size_of(pool, ty), align_of(pool, ty));
                self.var_types.insert(id, ty);
                Some(self.stack_slot(size, align))
            }
            Op::Varload(slot) => {
                let (var, ty) = self.var(slot)?;
                Some(match self.vars.get(&var) {
                    Some(&var) => self.b.use_var(var),
                    None => {
                        let (t, p) = (self.ty(ty)?, self.val(slot)?);
                        self.b.ins().load(t, MemFlagsData::new(), p, 0)
                    }
                })
            }
            Op::Varstore { slot, value } => {
                let (var, ty) = self.var(slot)?;
                let v = self.arg_of(value, ty)?;
                match self.vars.get(&var) {
                    Some(&var) => self.b.def_var(var, v),
                    None => {
                        let p = self.val(slot)?;
                        self.b.ins().store(MemFlagsData::new(), v, p, 0);
                    }
                }
                None
            }
            _ => unreachable!("an operation on a var"),
        })
    }

    fn in_register(&self, ty: TypeId) -> bool {
        let object = matches!(
            self.reach.world.pool.ty(ty),
            Type::Ref { .. } | Type::Array { .. } | Type::Null | Type::Ptr | Type::Size
        );
        !self.is_aggregate(ty) && (!object || self.flow.is_some())
    }

    /// The local that declares the `var` in `slot`, and its type.
    fn var(&self, slot: ValId) -> R<(u64, TypeId)> {
        let Val::Local(l, _) = *self.reach.world.pool.val(slot) else { return Err("no var".into()) };
        let ty = self.var_types.get(&l.0).ok_or("an unknown var")?;
        Ok((l.0, *ty))
    }
}
