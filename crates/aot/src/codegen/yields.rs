//! Safepoints of executables with multithreading, as Scala Native's `Lower.genGCYieldpoint`
//! without traps: a poll of the collector's stop flag at the entry of functions that call and
//! before backward jumps, and the mutator state around calls of `@blocking` externs.

use super::body::FnBuilder;
use crate::R;
use cranelift_codegen::ir::{
    GlobalValueData, InstBuilder, MemFlagsData, Signature, StackSlotData, StackSlotKind, Value, types,
};
use cranelift_codegen::isa::CallConv;
use cranelift_module::{FuncId, Linkage, Module};
use nir::{Attr, DefnKind, GlobalId};

/// The collector's flag that asks every thread to stop (`Synchronizer.c`).
const STOP_FLAG: &str = "Synchronizer_stopThreads";
/// `GC_MutatorThreadState_Unmanaged` of `ScalaNativeGC.h`.
const UNMANAGED: i64 = 1;

impl FnBuilder<'_, '_> {
    /// Stops the thread for a collection when the collector asks for it; the slow path keeps
    /// every register, so the values live here stay where the collector scans them.
    pub fn poll(&mut self) -> R<()> {
        if !self.decls.polls {
            return Ok(());
        }
        let flag =
            self.module.declare_data(STOP_FLAG, Linkage::Import, true, false).map_err(|e| e.to_string())?;
        let flag = self.module.declare_data_in_func(flag, self.b.func);
        if let GlobalValueData::Symbol { colocated, .. } = &mut self.b.func.global_values[flag] {
            *colocated = true;
        }
        let at = self.b.ins().symbol_value(self.decls.ptr, flag);
        let stop = self.b.ins().uload8(types::I32, MemFlagsData::new(), at, 0);
        let (slow, cont) = (self.b.create_block(), self.b.create_block());
        self.b.ins().brif(stop, slow, &[], cont, &[]);
        self.b.set_cold_block(slow);
        self.b.switch_to_block(slow);
        let wait = self.wait_for_collector()?;
        let wait = self.module.declare_func_in_func(wait, self.b.func);
        self.b.ins().call(wait, &[]);
        self.b.ins().jump(cont, &[]);
        self.b.switch_to_block(cont);
        Ok(())
    }

    /// `scivolo_aot_yield()`, which keeps every register and waits in C until the collection ends.
    fn wait_for_collector(&mut self) -> R<cranelift_module::FuncId> {
        let c_yield = self.decls.import(self.module, "scivolo_aot_gc_yield", &[], None)?;
        let sig = Signature::new(CallConv::PreserveAll);
        self.decls.define_generated(self.module, "scivolo_aot_yield", sig, |b, module| {
            let c_yield = module.declare_func_in_func(c_yield, b.func);
            b.ins().call(c_yield, &[]);
            b.ins().return_(&[]);
            Ok(())
        })
    }

    /// Whether a call of `g` is one of a `@blocking` extern, during which the collector does not
    /// wait for this thread.
    pub fn is_blocking_call(&mut self, g: GlobalId) -> bool {
        self.decls.polls
            && self.reach.world.defn(g).is_ok_and(|d| {
                matches!(d.kind, DefnKind::Declare { .. })
                    && d.attrs.iter().any(|a| matches!(a, Attr::Extern { blocking: true }))
            })
    }

    /// Calls `f` with `args` and gives its results. A `blocking` call is between
    /// `begin_carrier_block` and `end_carrier_block` and runs Unmanaged: before it,
    /// this thread publishes its registers and stack and the collector runs without waiting for
    /// it; after it, the thread waits for a running collection to end, `errno` unchanged, with a
    /// pointer-sized result in a frame slot. A `guarded` call is `c_unwind`'s.
    pub fn direct_call(&mut self, f: FuncId, args: &[Value], blocking: bool, guarded: bool) -> R<Vec<Value>> {
        if !blocking {
            return self.call_of(f, args, guarded);
        }
        let attempted = self.begin_carrier_block()?;
        let set = "scalanative_GC_set_mutator_thread_state";
        let set = self.decls.import(self.module, set, &[types::I32], None)?;
        let set = self.module.declare_func_in_func(set, self.b.func);
        let unmanaged = self.b.ins().iconst(types::I32, UNMANAGED);
        self.b.ins().call(set, &[unmanaged]);

        let result = self.call_of(f, args, guarded)?.first().copied();
        let ptr = self.decls.ptr;
        let slot = result.filter(|&r| self.b.func.dfg.value_type(r) == ptr).map(|r| {
            let data = StackSlotData::new(
                StackSlotKind::ExplicitSlot,
                ptr.bytes(),
                ptr.bytes().trailing_zeros() as u8,
            );
            let slot = self.b.create_sized_stack_slot(data);
            self.b.ins().stack_store(ptr, r, slot, 0);
            slot
        });

        let leave = self.decls.import(self.module, "scivolo_aot_blocking_leave", &[], None)?;
        let leave = self.module.declare_func_in_func(leave, self.b.func);
        self.b.ins().call(leave, &[]);
        self.end_carrier_block(attempted)?;
        Ok(match slot {
            Some(slot) => vec![self.b.ins().stack_load(ptr, ptr, slot, 0)],
            None => result.into_iter().collect(),
        })
    }
}
