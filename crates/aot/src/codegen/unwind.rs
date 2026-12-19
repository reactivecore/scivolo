//! Exceptions as a flag (ADR 0028): a thrown object waits in the thread's state; after each call
//! the caller jumps to its handler or returns at once, leaving the slot set.

use super::body::FnBuilder;
use super::intrinsics;
use super::thread_state::{self, EXCEPTION};
use crate::R;
use crate::optimize::Facts;
use cranelift_codegen::ir::{Block, InstBuilder, Value, types};
use nir::{Next, Op, Pool, Type, TypeId, ValId};

/// Whether `op` calls code that may throw.
pub fn may_throw(pool: &Pool, facts: &Facts, op: &Op) -> bool {
    match op {
        Op::Call { ptr, args, .. } if intrinsics::is_instruction(pool, *ptr, args.len()) => false,
        Op::Module(g) => !facts.constant_modules.contains(g) && !facts.early_modules.contains(g),
        op => matches!(op, Op::Call { .. } | Op::Box { .. } | Op::Unbox { .. }),
    }
}

impl FnBuilder<'_, '_> {
    /// After a call: to `unwind`'s handler with the thrown object, or out of this function, when
    /// the call threw.
    pub fn after_call(&mut self, unwind: &Next) -> R<()> {
        let exc = thread_state::load(&mut self.b, self.decls.ptr, EXCEPTION);
        let cont = self.b.create_block();
        match unwind {
            Next::Unwind(param, to) => {
                let handler = self.b.create_block();
                self.b.set_cold_block(handler);
                self.b.ins().brif(exc, handler, &[], cont, &[]);
                self.b.switch_to_block(handler);
                let zero = self.b.ins().iconst(self.decls.ptr, 0);
                thread_state::store(&mut self.b, zero, EXCEPTION);
                self.vals.insert(param.id.0, exc);
                self.jump(to)?;
            }
            _ => {
                let out = self.propagate_block();
                self.b.ins().brif(exc, out, &[], cont, &[]);
            }
        }
        self.b.switch_to_block(cont);
        Ok(())
    }

    /// `throw v`: to `unwind`'s handler, or out of this function with the slot set; `throw null`
    /// throws a NullPointerException, a value that is no Throwable a ClassCastException.
    pub fn throw(&mut self, v: ValId, unwind: &Next) -> R<()> {
        self.unwind = unwind.clone();
        let exc = self.val(v)?;
        self.null_check_of(v, exc)?;
        let world = &mut self.reach.world;
        let name = world.top("java.lang.Throwable");
        let throwable = TypeId(world.pool.types.intern(Type::Ref { name, exact: false, nullable: true }));
        let exc = self.cast(v, throwable)?;
        if let Next::Unwind(param, to) = unwind {
            self.vals.insert(param.id.0, exc);
            return self.jump(to);
        }
        thread_state::store(&mut self.b, exc, EXCEPTION);
        let out = self.propagate_block();
        self.b.ins().jump(out, &[]);
        Ok(())
    }

    fn propagate_block(&mut self) -> Block {
        *self.propagate.get_or_insert_with(|| self.b.create_block())
    }

    /// The block returning zero values to a caller that finds the slot set.
    pub fn define_propagate(&mut self) {
        let Some(block) = self.propagate else { return };
        self.b.set_cold_block(block);
        self.b.switch_to_block(block);
        let types: Vec<types::Type> = self.b.func.signature.returns.iter().map(|r| r.value_type).collect();
        let zeros: Vec<Value> = types
            .into_iter()
            .map(|t| match t {
                types::F32 => self.b.ins().f32const(0.0),
                types::F64 => self.b.ins().f64const(0.0),
                t => self.b.ins().iconst(t, 0),
            })
            .collect();
        self.b.ins().return_(&zeros);
    }
}
