//! `llvm.*` intrinsics Cranelift has instructions for, the others call C (`c/natives.c`); and the
//! entry function of threads.

use super::body::FnBuilder;
use crate::R;
use cranelift_codegen::ir::{DataFlowGraph, InstBuilder, InstructionData, Opcode, Value, types};
use cranelift_module::Module;
use nir::{MemoryOrder, Pool, Val, ValId};

/// The extern that returns the address of the exported method `THREAD_ENTRY` of
/// `THREAD_ENTRY_OWNER` (`nativeThreadStart.c` of Scala Native).
const THREAD_ENTRY_GETTER: &str = "scalanative_NativeThread_start_fn";
pub const THREAD_ENTRY: &str = "scalanative_NativeThread_start";
const THREAD_ENTRY_OWNER: &str = "scala.scalanative.runtime.NativeThread$";
/// `atomic_thread_fence`.
const THREAD_FENCE: &str = "scalanative_atomic_thread_fence";
/// The start of the names of the externs that return a C `memory_order`.
const ORDER_PREFIX: &str = "scalanative_atomic_memory_order_";
/// The C `memory_order`s by number, the ends of their externs' names and the orders of their fences.
const C_ORDERS: [(&str, MemoryOrder); 6] = [
    ("relaxed", MemoryOrder::Monotonic),
    ("consume", MemoryOrder::Acquire),
    ("acquire", MemoryOrder::Acquire),
    ("release", MemoryOrder::Release),
    ("acq_rel", MemoryOrder::AcqRel),
    ("seq_cst", MemoryOrder::SeqCst),
];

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

/// The number of the C `memory_order` that extern `name` returns.
fn c_order(name: &str) -> Option<usize> {
    let order = name.strip_prefix(ORDER_PREFIX)?;
    C_ORDERS.iter().position(|&(n, _)| n == order)
}

/// The order `number` stands for: sequentially consistent unless it is a constant C `memory_order`.
fn order_of(dfg: &DataFlowGraph, number: Value) -> MemoryOrder {
    let constant = dfg.value_def(number).inst().and_then(|i| match dfg.insts[i] {
        InstructionData::UnaryImm { opcode: Opcode::Iconst, imm } => usize::try_from(imm.bits()).ok(),
        _ => None,
    });
    constant.and_then(|n| C_ORDERS.get(n)).map_or(MemoryOrder::SeqCst, |&(_, order)| order)
}

/// Whether a call of `ptr` with `args` arguments is translated to instructions that cannot throw.
pub fn is_instruction(pool: &Pool, ptr: ValId, args: usize) -> bool {
    let Some(name) = c_name(pool, ptr) else { return false };
    name == THREAD_FENCE
        || c_order(&name).is_some()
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
            let order = self.fence_order(args)?;
            self.fence(order);
            return Ok(Some(self.b.ins().iconst(types::I8, 0)));
        }
        if let Some(order) = c_order(&name) {
            return Ok(Some(self.b.ins().iconst(types::I32, order as i64)));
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
            "copysign" if args.len() >= 2 => {
                let y = self.val(args[1])?;
                self.b.ins().fcopysign(x, y)
            }
            _ => return Ok(None),
        }))
    }

    /// The order of an `atomic_thread_fence` with `args`.
    fn fence_order(&mut self, args: &[ValId]) -> R<MemoryOrder> {
        let Some(&order) = args.first() else { return Ok(MemoryOrder::SeqCst) };
        let order = self.val(order)?;
        Ok(order_of(&self.b.func.dfg, order))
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

#[cfg(test)]
mod tests {
    use super::*;
    use cranelift_codegen::ir::Function;
    use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};

    #[test]
    fn fences_have_the_order_of_their_c_constant_or_the_strongest() {
        let (mut func, mut ctx) = (Function::new(), FunctionBuilderContext::new());
        let mut b = FunctionBuilder::new(&mut func, &mut ctx);
        let block = b.create_block();
        let parameter = b.append_block_param(block, types::I32);
        b.switch_to_block(block);

        let mut order = |n: i64| {
            let number = b.ins().iconst(types::I32, n);
            order_of(&b.func.dfg, number)
        };
        let named = |name: &str| c_order(&format!("{ORDER_PREFIX}{name}")).unwrap() as i64;
        assert_eq!((named("relaxed"), named("consume"), named("acquire")), (0, 1, 2));
        assert_eq!((named("release"), named("acq_rel"), named("seq_cst")), (3, 4, 5));
        assert!(order(named("acquire")) == MemoryOrder::Acquire);
        assert!(order(named("release")) == MemoryOrder::Release);
        assert!(order(named("acq_rel")) == MemoryOrder::AcqRel);
        for strongest in [named("seq_cst"), 6, -1] {
            assert!(order(strongest) == MemoryOrder::SeqCst);
        }
        assert!(order_of(&b.func.dfg, parameter) == MemoryOrder::SeqCst);
    }
}
