// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   tools/src/main/scala/scala/scalanative/codegen/Lower.scala
//! Calls of `@blocking` externs in virtual threads: the scheduler is told before and after one
//! that the carrier may block (`Blocker.begin` and `end`), so that it can start another carrier.

use super::body::FnBuilder;
use super::thread_state::{self, EXCEPTION};
use super::{Decls, stubs};
use crate::R;
use crate::reach::Reach;
use cranelift_codegen::ir::{AbiParam, InstBuilder, Signature, Value, types};
use cranelift_module::{FuncId, Linkage, Module};
use cranelift_object::ObjectModule;
use nir::GlobalId;

/// The trait of virtual threads, which `Blocker` tells apart; `java.lang.VirtualThread` extends it.
const VIRTUAL_THREAD: &str = "scala.scalanative.runtime.VirtualThread";
const BLOCKER: &str = "scala.scalanative.runtime.Blocker$";
const BLOCKER_BEGIN: &str = "D5beginzEO";
const BLOCKER_END: &str = "D3endzuEO";
/// The generated function that calls `Blocker.begin` in a program with virtual threads.
const BEGIN: &str = "scivolo_aot_carrier_block_begin";
/// The generated function that calls `Blocker.end` in a program with virtual threads.
const END: &str = "scivolo_aot_carrier_block_end";

/// Whether the program creates a virtual thread, also one of a class of its own.
fn creates_virtual_threads(reach: &mut Reach) -> bool {
    let name = reach.world.top(VIRTUAL_THREAD);
    let Some(virtual_thread) = reach.classes.find(name) else { return false };
    reach.allocated.iter().any(|&cls| reach.classes.get(cls).ancestors.contains(&virtual_thread))
}

/// Reaches `Blocker.begin` and `end` once the program creates a virtual thread.
pub fn reach_blocker(module: &mut ObjectModule, reach: &mut Reach, decls: &mut Decls) -> R<()> {
    if creates_virtual_threads(reach) {
        for sig in [BLOCKER_BEGIN, BLOCKER_END] {
            let g = blocker_member(reach, sig);
            decls.func(module, reach, g)?;
        }
    }
    Ok(())
}

fn blocker_member(reach: &mut Reach, sig: &str) -> GlobalId {
    let blocker = reach.world.top(BLOCKER);
    reach.world.member(blocker, sig)
}

/// Declares `BEGIN`, which returns whether the scheduler compensates for the blocked carrier.
fn declare_begin(module: &mut ObjectModule, decls: &Decls) -> R<FuncId> {
    let mut sig = Signature::new(decls.call_conv);
    sig.returns.push(AbiParam::new(types::I8));
    module.declare_function(BEGIN, Linkage::Local, &sig).map_err(|e| e.to_string())
}

/// Declares `END`, which takes the result of `BEGIN`.
fn declare_end(module: &mut ObjectModule, decls: &Decls) -> R<FuncId> {
    let mut sig = Signature::new(decls.call_conv);
    sig.params.push(AbiParam::new(types::I8));
    module.declare_function(END, Linkage::Local, &sig).map_err(|e| e.to_string())
}

/// Defines `BEGIN` and `END` when everything is reached: they call `Blocker.begin` and `end` if
/// the program creates virtual threads, else do nothing. `END` also does nothing after a `false`
/// of `BEGIN`, and while an exception from a callback of the C function is pending, which in
/// Scala Native unwinds past `Blocker.end`.
pub fn define(module: &mut ObjectModule, reach: &mut Reach, decls: &mut Decls) -> R<()> {
    let blocker = match creates_virtual_threads(reach) {
        true => {
            let (begin, end) = (blocker_member(reach, BLOCKER_BEGIN), blocker_member(reach, BLOCKER_END));
            Some((decls.func(module, reach, begin)?, decls.func(module, reach, end)?))
        }
        false => None,
    };
    let ptr = decls.ptr;

    let begin = declare_begin(module, decls)?;
    let sig = module.declarations().get_function_decl(begin).signature.clone();
    stubs::define_function(module, begin, sig, |b, module, _| {
        let attempted = match blocker {
            Some((begin, _)) => {
                let begin = module.declare_func_in_func(begin, b.func);
                let receiver = b.ins().iconst(ptr, 0);
                let call = b.ins().call(begin, &[receiver]);
                b.inst_results(call)[0]
            }
            None => b.ins().iconst(types::I8, 0),
        };
        b.ins().return_(&[attempted]);
        Ok(())
    })?;

    let end = declare_end(module, decls)?;
    let sig = module.declarations().get_function_decl(end).signature.clone();
    stubs::define_function(module, end, sig, |b, module, args| {
        if let Some((_, end)) = blocker {
            let (attempted, call, done) = (b.create_block(), b.create_block(), b.create_block());
            b.ins().brif(args[0], attempted, &[], done, &[]);

            b.switch_to_block(attempted);
            let pending = thread_state::load(b, ptr, EXCEPTION);
            b.ins().brif(pending, done, &[], call, &[]);

            b.switch_to_block(call);
            let end = module.declare_func_in_func(end, b.func);
            let receiver = b.ins().iconst(ptr, 0);
            b.ins().call(end, &[receiver, args[0]]);
            b.ins().jump(done, &[]);

            b.switch_to_block(done);
        }
        b.ins().return_(&[]);
        Ok(())
    })
}

impl FnBuilder<'_, '_> {
    /// Tells the scheduler that the carrier may block; leaves through the instruction's unwind
    /// edge if it throws. Returns the argument of `end_carrier_block`.
    pub fn begin_carrier_block(&mut self) -> R<Value> {
        let begin = declare_begin(self.module, self.decls)?;
        let begin = self.module.declare_func_in_func(begin, self.b.func);
        let call = self.b.ins().call(begin, &[]);
        let attempted = self.b.inst_results(call)[0];
        let unwind = self.unwind.clone();
        self.after_call(&unwind)?;
        Ok(attempted)
    }

    /// Tells the scheduler that the carrier no longer blocks; an exception it throws is pending
    /// after, as one of the C call.
    pub fn end_carrier_block(&mut self, attempted: Value) -> R<()> {
        let end = declare_end(self.module, self.decls)?;
        let end = self.module.declare_func_in_func(end, self.b.func);
        self.b.ins().call(end, &[attempted]);
        Ok(())
    }
}
