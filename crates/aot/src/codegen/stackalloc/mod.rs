//! `stackalloc`: a fixed slot of the frame, or a conservatively scanned array from the collector.

mod cycles;
#[cfg(test)]
mod tests;

use super::body::FnBuilder;
use crate::R;
use cranelift_codegen::ir::{InstBuilder, MemFlagsData, StackSlotData, StackSlotKind, Value, types};
use cranelift_module::Module;
use nir::{Body, Inst, Op, Pool, TypeId, Val, ValId};
use std::collections::HashMap;
use vm::{align_of, size_of};

const BLOB_ARRAY: &str = "scala.scalanative.runtime.BlobArray";
/// The largest `stackalloc` that becomes a slot of the frame, in bytes.
const MAX_SLOT: u64 = 64 * 1024;

/// Finds the `stackalloc`s of `body` that are slots of the frame, by their locals, with their sizes
/// in bytes: those of a constant count and at most `MAX_SLOT` that run at most once per call.
pub fn slots(pool: &Pool, body: &Body) -> HashMap<u64, u32> {
    let (mut slots, mut on_cycles, mut block) = (HashMap::new(), None, 0);
    for (n, inst) in body.insts.iter().enumerate() {
        match inst {
            Inst::Label(..) if n > 0 => block += 1,
            Inst::Let { id, op: Op::Stackalloc { ty, n }, .. } => {
                let repeated = on_cycles.get_or_insert_with(|| cycles::blocks_on_cycles(body))[block];
                if let Some(bytes) = fixed_size(pool, *ty, *n).filter(|_| !repeated) {
                    slots.insert(id.0, bytes);
                }
            }
            _ => {}
        }
    }
    slots
}

/// The size of a `stackalloc` of `n` values of type `ty`, at least one byte, if `n` is a constant
/// and the size at most `MAX_SLOT`.
fn fixed_size(pool: &Pool, ty: TypeId, n: ValId) -> Option<u32> {
    let count = match *pool.val(n) {
        Val::Int(k) => u64::try_from(k).ok()?,
        Val::Long(k) => u64::try_from(k).ok()?,
        Val::Size(k) => k,
        _ => return None,
    };
    let bytes = count.max(1).checked_mul(size_of(pool, ty) as u64)?.max(1);
    (bytes <= MAX_SLOT).then_some(bytes as u32)
}

impl FnBuilder<'_, '_> {
    /// Allocates zeroed memory for `n` values of type `ty`, the `stackalloc` of local `id`, and
    /// returns its address: the slot of the frame `slots` gives it, or a new array of the
    /// collector, which lives until the `stackalloc` runs again or the function returns, and as
    /// long as anything the collector scans points into it.
    pub fn stackalloc(&mut self, id: u64, ty: TypeId, n: ValId) -> R<Value> {
        match self.stackalloc_slots.get(&id) {
            Some(&bytes) => self.zeroed_slot(bytes, align_of(&self.reach.world.pool, ty)),
            None => self.blob(ty, n),
        }
    }

    fn zeroed_slot(&mut self, bytes: u32, align: u32) -> R<Value> {
        let ptr = self.decls.ptr;
        let addr = self.stack_slot(bytes, align);
        if bytes <= ptr.bytes() && bytes.is_power_of_two() {
            let zero = self
                .b
                .ins()
                .iconst(types::Type::int_with_byte_size(bytes as u16).expect("an integer type"), 0);
            self.b.ins().store(MemFlagsData::new(), zero, addr, 0);
            return Ok(addr);
        }
        let memset = self.decls.import(self.module, "memset", &[ptr, types::I32, ptr], Some(ptr))?;
        let (zero, len) = (self.b.ins().iconst(types::I32, 0), self.b.ins().iconst(ptr, bytes as i64));
        let fref = self.module.declare_func_in_func(memset, self.b.func);
        self.b.ins().call(fref, &[addr, zero, len]);
        Ok(addr)
    }

    /// The address of zeroed memory for `n` values of type `ty` in a new array, whose address a
    /// slot of the frame holds.
    fn blob(&mut self, ty: TypeId, n: ValId) -> R<Value> {
        let ptr = self.decls.ptr;
        let cls = self.reach.link_top(BLOB_ARRAY)?;
        self.reach.allocate(cls);
        let count = self.val(n)?;
        let count = match self.b.func.dfg.value_type(count) == ptr {
            true => count,
            false => self.b.ins().uextend(ptr, count),
        };
        let size = self.b.ins().iconst(ptr, size_of(&self.reach.world.pool, ty) as i64);
        let rtti = self.rtti_addr(cls)?;

        let alloc = self.decls.import(self.module, "scivolo_aot_stackalloc", &[ptr; 4], Some(ptr))?;
        let fref = self.module.declare_func_in_func(alloc, self.b.func);
        let align = ptr.bytes().trailing_zeros() as u8;
        let slot = StackSlotData::new(StackSlotKind::ExplicitSlot, ptr.bytes(), align);
        let slot = self.b.create_sized_stack_slot(slot);
        let slot = self.b.ins().stack_addr(ptr, slot, 0);
        let call = self.b.ins().call(fref, &[slot, rtti, count, size]);
        Ok(self.b.inst_results(call)[0])
    }
}
