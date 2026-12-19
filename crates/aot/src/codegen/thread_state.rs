//! The running thread's state (`scivolo_aot_state_t` in `c/state.h`), whose address the pinned
//! register (x21 on arm64, r15 on x86-64) holds in generated code, and the C entries that set it.

use super::body::FnBuilder;
use super::c_names::extern_name;
use super::{Decls, c_unwind, stubs};
use crate::R;
use cranelift_codegen::ir::{InstBuilder, MemFlagsData, Value, types};
use cranelift_frontend::FunctionBuilder;
use cranelift_module::{FuncId, Linkage, Module};
use cranelift_object::ObjectModule;
use nir::{DefnKind, GlobalId};

/// The offset of the thrown object waiting for a handler.
pub const EXCEPTION: i32 = 0;
/// The offset of the limit below which a function throws StackOverflowError.
pub const STACK_LIMIT: i32 = 8;
/// The offset of the collector's allocator of the thread.
pub const ALLOCATOR: i32 = 16;
/// The offset of the address of the mark byte of address 0.
pub const MARKS: i32 = 24;

/// Loads the word at `offset` of the state, of pointer type `ptr`.
pub fn load(b: &mut FunctionBuilder, ptr: types::Type, offset: i32) -> Value {
    let state = b.ins().get_pinned_reg(ptr);
    b.ins().load(ptr, MemFlagsData::new(), state, offset)
}

/// Stores `word`, of pointer type, at `offset` of the state.
pub fn store(b: &mut FunctionBuilder, word: Value, offset: i32) {
    let ptr = b.func.dfg.value_type(word);
    let state = b.ins().get_pinned_reg(ptr);
    b.ins().store(MemFlagsData::new(), word, state, offset);
}

impl FnBuilder<'_, '_> {
    /// After a call of `g`, if it is a C function of continuations, which may return on another
    /// stack and thread than it was called on: sets the pinned register to the calling thread's
    /// state, with the bounds and limit of the stack that runs.
    pub fn reload_after(&mut self, g: GlobalId) -> R<()> {
        let world = &mut self.reach.world;
        let switches = self.decls.continuations
            && world.defn(g).is_ok_and(|d| matches!(d.kind, DefnKind::Declare { .. }))
            && extern_name(&world.pool, g).is_some_and(|n| n.starts_with(stubs::CONTINUATIONS));
        if !switches {
            return Ok(());
        }
        let current = self.decls.import(self.module, CURRENT_STATE, &[], Some(self.decls.ptr))?;
        let current = self.module.declare_func_in_func(current, self.b.func);
        let call = self.b.ins().call(current, &[]);
        let state = self.b.inst_results(call)[0];
        self.b.ins().set_pinned_reg(state);
        Ok(())
    }
}

/// The C function that gives the calling thread's state with the bounds of the stack that runs
/// (`c/rt.c`).
const CURRENT_STATE: &str = "scivolo_aot_current_state";

/// Whether a C entry runs its target in a managed scope (multithreading).
#[derive(Clone, Copy)]
pub enum Scope {
    /// Runs the target in the scope of the caller.
    Plain,
    /// Makes the thread take part in collections while the target runs, also on a thread C
    /// created or during a blocking call.
    Managed,
}

/// Defines function `entry`, which C calls: it sets the pinned register to the calling thread's
/// state, with the bounds of the stack that runs (also a new continuation's), calls `target` of
/// the same signature with its arguments and restores the register for C. An exception `target`
/// throws stays in the state, for the generated code that called C; when that code called C
/// through a guarded call, the entry returns to it at once (`c_unwind`). With `Scope::Managed` the
/// call is between `scivolo_aot_enter_managed` and `scivolo_aot_leave_managed`
/// (`c/managed_scope.c`), as Scala Native's `Lower` guards an extern function.
pub fn define_c_entry(
    module: &mut ObjectModule,
    decls: &mut Decls,
    entry: FuncId,
    target: FuncId,
    scope: Scope,
) -> R<()> {
    let ptr = decls.ptr;
    let current = decls.import(module, CURRENT_STATE, &[], Some(ptr))?;
    let managed = match scope {
        Scope::Plain => None,
        Scope::Managed => Some((
            decls.import(module, "scivolo_aot_enter_managed", &[], Some(ptr))?,
            decls.import(module, "scivolo_aot_leave_managed", &[ptr], None)?,
        )),
    };
    let (enter_scala, leave_scala) = (
        decls.import(module, c_unwind::ENTER_SCALA, &[], Some(ptr))?,
        decls.import(module, c_unwind::LEAVE_SCALA, &[ptr], None)?,
    );
    let sig = module.declarations().get_function_decl(entry).signature.clone();
    stubs::define_function(module, entry, sig, |b, module, args| {
        let of_c = b.ins().get_pinned_reg(ptr);
        let scope = managed.map(|(enter, _)| {
            let enter = module.declare_func_in_func(enter, b.func);
            let call = b.ins().call(enter, &[]);
            b.inst_results(call)[0]
        });
        let current = module.declare_func_in_func(current, b.func);
        let call = b.ins().call(current, &[]);
        let state = b.inst_results(call)[0];
        b.ins().set_pinned_reg(state);
        let enter_scala = module.declare_func_in_func(enter_scala, b.func);
        let call = b.ins().call(enter_scala, &[]);
        let guard = b.inst_results(call)[0];

        let target = module.declare_func_in_func(target, b.func);
        let call = b.ins().call(target, args);
        let results = b.inst_results(call).to_vec();

        if let (Some((_, leave)), Some(scope)) = (managed, scope) {
            let leave = module.declare_func_in_func(leave, b.func);
            b.ins().call(leave, &[scope]);
        }
        let leave_scala = module.declare_func_in_func(leave_scala, b.func);
        b.ins().call(leave_scala, &[guard]);
        b.ins().set_pinned_reg(of_c);
        b.ins().return_(&results);
        Ok(())
    })
}

/// Defines function `entry`, which C calls, as the C entry of a new local function, and returns
/// that one, which the caller defines with the body of `entry`.
pub fn behind_c_entry(
    module: &mut ObjectModule,
    decls: &mut Decls,
    entry: FuncId,
    scope: Scope,
) -> R<FuncId> {
    let decl = module.declarations().get_function_decl(entry);
    let (name, sig) = (format!("{}.body", decl.linkage_name(entry)), decl.signature.clone());
    let body = module.declare_function(&name, Linkage::Local, &sig).map_err(|e| e.to_string())?;
    define_c_entry(module, decls, entry, body, scope)?;
    Ok(body)
}
