// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nativelib/src/main/resources/scala-native/gc/immix/Allocator.h
//! The allocation of objects with the collector's allocator of the thread.

use super::body::FnBuilder;
use super::thread_state::{self, ALLOCATOR, MARKS};
use crate::R;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{Block, InstBuilder, MemFlagsData, Value, types};
use cranelift_module::{FuncId, Module};

/// The largest object compiled code allocates without a call, in bytes.
const MAX_INLINE: u32 = 64;
/// The alignment of objects, and the bytes cleared at once.
const ALIGNMENT: u32 = 16;
/// The offsets of the next free address and of the end of the free space in an `Allocator`.
const CURSOR: i32 = 8;
const LIMIT: i32 = 16;
/// The mark of an object allocated since the last collection.
const ALLOCATED: i64 = 2;

/// The C function that allocates an object where the thread's block has no room.
const SLOW: &str = "scivolo_aot_new_slow";

impl FnBuilder<'_, '_> {
    /// Allocates a zeroed object of `size` bytes with metadata `rtti`, in a release build a small one
    /// without a call.
    pub fn allocated_object(&mut self, rtti: Value, size: u32) -> R<Value> {
        let ptr = self.decls.ptr;
        let bytes = self.b.ins().iconst(ptr, i64::from(size));
        if self.flow.is_none() || size > MAX_INLINE {
            return self.allocated("scivolo_gc_try_alloc", SLOW, &[rtti, bytes]);
        }
        let slow = self.decls.import(self.module, SLOW, &[ptr, ptr], Some(ptr))?;
        let size = size.next_multiple_of(ALIGNMENT);
        let (free, full, done) = (self.b.create_block(), self.b.create_block(), self.b.create_block());
        self.b.append_block_param(done, ptr);

        let allocator = thread_state::load(&mut self.b, ptr, ALLOCATOR);
        let object = self.load(ptr, allocator, CURSOR);
        let limit = self.load(ptr, allocator, LIMIT);
        let end = self.b.ins().iadd_imm_u(object, i64::from(size));
        let fits = self.b.ins().icmp(IntCC::UnsignedLessThanOrEqual, end, limit);
        self.b.ins().brif(fits, free, &[], full, &[]);

        self.b.switch_to_block(free);
        let flags = MemFlagsData::trusted();
        self.b.ins().store(flags, end, allocator, CURSOR);
        let zero = self.b.ins().iconst(types::I64, 0);
        let zeros = self.b.ins().splat(types::I64X2, zero);
        for at in (0..size).step_by(ALIGNMENT as usize) {
            self.b.ins().store(flags, zeros, object, at as i32);
        }
        self.b.ins().store(flags, rtti, object, 0);
        let marks = thread_state::load(&mut self.b, ptr, MARKS);
        let index = self.b.ins().ushr_imm_u(object, i64::from(ALIGNMENT.trailing_zeros()));
        let mark = self.b.ins().iadd(marks, index);
        let allocated = self.b.ins().iconst(types::I8, ALLOCATED);
        self.b.ins().store(flags, allocated, mark, 0);
        self.b.ins().jump(done, &[object.into()]);

        self.allocate_slow(slow, &[rtti, bytes], full, done)
    }

    /// The object C function `fast` makes of `args` with the thread's allocator, else `slow` of `args`,
    /// which may throw.
    pub fn allocated(&mut self, fast: &'static str, slow: &'static str, args: &[Value]) -> R<Value> {
        let ptr = self.decls.ptr;
        let types = vec![ptr; args.len() + 1];
        let fast = self.decls.import(self.module, fast, &types, Some(ptr))?;
        let slow = self.decls.import(self.module, slow, &types[1..], Some(ptr))?;
        let (full, done) = (self.b.create_block(), self.b.create_block());
        self.b.append_block_param(done, ptr);

        let allocator = thread_state::load(&mut self.b, ptr, ALLOCATOR);
        let object = self.called(fast, &[args, &[allocator]].concat());
        self.b.ins().brif(object, done, &[object.into()], full, &[]);
        self.allocate_slow(slow, args, full, done)
    }

    /// Fills block `full`, taken when the thread's block has no room: jumps to `done` with what `slow`
    /// makes of `args`, unless it throws. Goes on in `done`, whose parameter is the object.
    fn allocate_slow(&mut self, slow: FuncId, args: &[Value], full: Block, done: Block) -> R<Value> {
        self.b.set_cold_block(full);
        self.b.switch_to_block(full);
        let object = self.called(slow, args);
        let unwind = self.unwind.clone();
        self.after_call(&unwind)?;
        if let Some(after) = self.b.current_block() {
            self.b.set_cold_block(after);
        }
        self.b.ins().jump(done, &[object.into()]);
        self.b.switch_to_block(done);
        Ok(self.b.block_params(done)[0])
    }

    /// The result of a call of `f`, a C function linked into the executable, with `args`: a direct call,
    /// without the address of `f` in a register.
    fn called(&mut self, f: FuncId, args: &[Value]) -> Value {
        let f = self.module.declare_func_in_func(f, self.b.func);
        self.b.func.dfg.ext_funcs[f].colocated = true;
        let call = self.b.ins().call(f, args);
        self.b.inst_results(call)[0]
    }
}
