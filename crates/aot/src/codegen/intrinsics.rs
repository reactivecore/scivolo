//! `llvm.*` intrinsics Cranelift has instructions for, the others call C (`c/natives.c`); and the
//! entry function of threads.

use super::body::FnBuilder;
use crate::R;
use cranelift_codegen::ir::{InstBuilder, Value, types};
use cranelift_module::Module;
use nir::{Pool, Val, ValId};

/// The extern that returns the address of the exported method `THREAD_ENTRY` of
/// `THREAD_ENTRY_OWNER` (`nativeThreadStart.c` of Scala Native).
const THREAD_ENTRY_GETTER: &str = "scalanative_NativeThread_start_fn";
pub const THREAD_ENTRY: &str = "scalanative_NativeThread_start";
const THREAD_ENTRY_OWNER: &str = "scala.scalanative.runtime.NativeThread$";
/// `atomic_thread_fence`; the fence for it is sequentially consistent, whatever its order.
const THREAD_FENCE: &str = "scalanative_atomic_thread_fence";
/// The extern that returns `memory_order_release`, the order `Statics.releaseFence` fences with.
const RELEASE_ORDER: &str = "scalanative_atomic_memory_order_release";
const MEMORY_ORDER_RELEASE: i64 = 3;

/// The `llvm.*` intrinsics with an instruction, and their numbers of arguments or more.
const INSTRUCTIONS: [(&str, usize); 12] = [
    ("ceil", 1),
    ("floor", 1),
    ("sqrt", 1),
    ("fabs", 1),
    ("trunc", 1),
    ("rint", 1),
    ("nearbyint", 1),
    ("ctlz", 1),
    ("cttz", 1),
    ("ctpop", 1),
    ("bswap", 1),
    ("copysign", 2),
];

/// The name of the C function `ptr` is, if it is one.
fn c_name(pool: &Pool, ptr: ValId) -> Option<String> {
    let Val::Global(g, _) = *pool.val(ptr) else { return None };
    pool.member_sig(g).and_then(nir::demangle::extern_name)
}

/// The name of intrinsic `llvm.<name>.<type>`.
fn llvm_name(name: &str) -> Option<&str> {
    name.strip_prefix("llvm.").and_then(|n| n.split('.').next())
}

/// Whether a call of `ptr` with `args` arguments is translated to instructions that cannot throw.
pub fn is_instruction(pool: &Pool, ptr: ValId, args: usize) -> bool {
    let Some(name) = c_name(pool, ptr) else { return false };
    name == THREAD_FENCE
        || name == RELEASE_ORDER
        || llvm_name(&name).is_some_and(|n| INSTRUCTIONS.iter().any(|&(i, least)| i == n && args >= least))
}

impl FnBuilder<'_, '_> {
    /// The value of a call of `ptr` with `args` if `ptr` is an intrinsic with an instruction or
    /// returns the entry function of threads.
    pub fn intrinsic(&mut self, ptr: ValId, args: &[ValId]) -> R<Option<Value>> {
        let Some(name) = c_name(&self.reach.world.pool, ptr) else { return Ok(None) };
        if name == THREAD_ENTRY_GETTER {
            return self.thread_entry().map(Some);
        }
        if name == THREAD_FENCE {
            self.b.ins().fence();
            return Ok(Some(self.b.ins().iconst(types::I8, 0)));
        }
        if name == RELEASE_ORDER {
            return Ok(Some(self.b.ins().iconst(types::I32, MEMORY_ORDER_RELEASE)));
        }
        let Some(op) = llvm_name(&name) else { return Ok(None) };
        let op = op.to_owned();
        let Some(&first) = args.first() else { return Ok(None) };
        let x = self.val(first)?;
        let ins = self.b.ins();
        Ok(Some(match op.as_str() {
            "ceil" => ins.ceil(x),
            "floor" => ins.floor(x),
            "sqrt" => ins.sqrt(x),
            "fabs" => ins.fabs(x),
            "trunc" => ins.trunc(x),
            "rint" | "nearbyint" => ins.nearest(x),
            "ctlz" => ins.clz(x),
            "cttz" => ins.ctz(x),
            "ctpop" => ins.popcnt(x),
            "bswap" => ins.bswap(x),
            "copysign" if args.len() == 2 => {
                let y = self.val(args[1])?;
                self.b.ins().fcopysign(x, y)
            }
            _ => return Ok(None),
        }))
    }

    /// The address of `NativeThread.threadEntryPoint`, which a new thread starts with.
    fn thread_entry(&mut self) -> R<Value> {
        let owner = self.reach.world.top(THREAD_ENTRY_OWNER);
        let sig = format!("C{}{THREAD_ENTRY}", THREAD_ENTRY.len());
        let entry = self.reach.world.member(owner, &sig);
        let entry = self.decls.func(self.module, self.reach, entry)?;
        let entry = self.module.declare_func_in_func(entry, self.b.func);
        Ok(self.b.ins().func_addr(self.decls.ptr, entry))
    }
}
