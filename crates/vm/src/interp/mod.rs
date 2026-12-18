//! Executes NIR method bodies.

mod bridge;
pub mod code;
mod compute;
mod devirtualize;
mod dispatch;
mod exec;
mod extern_calls;
mod fold;
mod funcs;
mod handlers;
mod inline;
mod inlined;
mod invoke;
mod lower;
mod memory;
mod names;
mod operands;
mod ops;
mod profile;
mod reflective;
mod rename;
mod shortcut;
mod speculate;
mod unwind;
mod value;

use crate::{Link, Vm, VmError};
use nir::{DefnKind, GlobalId};
use std::rc::Rc;

pub use bridge::bridge;
pub use dispatch::lookup_order;
pub use extern_calls::{Fit, fits};
pub use funcs::{Func, FuncId, Funcs, StackGuard, func_of_ref, func_ref, is_func_ref};
pub use ops::box_method;
pub use reflective::{BOXED_UNIT, box_class, proxied, proxy_signature};
pub use unwind::{Flow, Unwind, Unwound};

impl Vm {
    /// The function defined by the method or extern `name`.
    pub fn func(&mut self, name: GlobalId) -> Result<FuncId, VmError> {
        if let Some(&id) = self.funcs.by_name.get(&name) {
            return Ok(id);
        }
        self.link_owner(name)?;
        if let Some(&id) = self.funcs.by_name.get(&name) {
            return Ok(id);
        }
        let func = match self.native(name) {
            Some(native) => Func::Native { name, native: Rc::new(native) },
            None => {
                let defn = self.world.defn(name)?;
                match &defn.kind {
                    DefnKind::Define { .. } => Func::Nir { name, defn, code: None, retired: None },
                    _ => return Err(VmError::Link(Link::Native(self.world.name(name)))),
                }
            }
        };
        let id = self.funcs.all.len() as FuncId;
        self.funcs.all.push(func);
        self.funcs.by_name.insert(name, id);
        Ok(id)
    }

    pub fn call_global(&mut self, name: GlobalId, args: &[u64]) -> Flow {
        let f = self.func(name)?;
        self.call(f, args)
    }

    /// Calls `target`, a function value of type `ty`: a function reference, a trampoline, or
    /// the address of a C function.
    pub fn call_value_typed(&mut self, target: u64, ty: nir::TypeId, args: &[u64]) -> Flow {
        if is_func_ref(target) || self.callbacks.target(target as usize).is_some() {
            return self.call_value(target, args);
        }
        if target == 0 {
            return self.null_pointer();
        }
        self.call_c(target as usize, ty, args)
    }

    /// Calls the function behind a function reference or an extern address.
    pub fn call_value(&mut self, target: u64, args: &[u64]) -> Flow {
        if !is_func_ref(target) {
            return match self.callbacks.target(target as usize) {
                Some(f) => self.call(f, args),
                None => Err(VmError::Link(Link::RawPointer(target as usize)).into()),
            };
        }
        self.call(funcs::func_of_ref(target), args)
    }

    /// `defn` lowered, with modules constructed by now, and not failed in a macro expansion, as
    /// constants.
    pub fn lower_code(&mut self, defn: Rc<nir::Defn>) -> code::Code {
        let (modules, initializing) = (&self.modules, &self.threads.initializing);
        let failed = &self.quotes.uninitialized;
        let constructed = |g: GlobalId| match initializing.contains_key(&g) || failed.contains(&g) {
            true => None,
            false => modules.get(&g).map(|&obj| obj as u64),
        };
        let defn = extern_calls::fit_calls(&mut self.world, defn);
        lower::lower(defn, &mut self.world.pool, &constructed)
    }

    /// Counts a call of `f` running `code`, lowering `f` again once it is hot.
    #[inline]
    pub fn count_call(&mut self, f: FuncId, code: &code::Code) {
        let n = code.calls.get();
        if n <= self.funcs.tier_up_after {
            code.calls.set(n + 1);
            if n == self.funcs.tier_up_after && !self.funcs.no_inline {
                self.tier_up(f);
            }
        }
    }

    pub fn call(&mut self, f: FuncId, args: &[u64]) -> Flow {
        let code = match &self.funcs.all[f as usize] {
            Func::Native { native, .. } => return native.clone().call(self, args),
            Func::Proxy { proxy, .. } => return self.call_proxy(&proxy.clone(), args),
            Func::Nir { code: Some(code), .. } => code.clone(),
            Func::Nir { defn, code: None, .. } => {
                let code = Rc::new(self.lower_code(defn.clone()));
                if let Func::Nir { code: slot, .. } = &mut self.funcs.all[f as usize] {
                    *slot = Some(code.clone());
                }
                code
            }
        };
        if self.stack_exhausted() {
            return self.stack_overflow();
        }
        self.count_call(f, &code);
        if !self.funcs.instrumented() {
            return match &code.shortcut {
                Some(s) => self.shortcut(&code, s, args),
                None => self.exec(&code, args),
            };
        }
        if self.funcs.profile.on {
            self.funcs.profile.count(f);
        }
        self.funcs.stack.push(f);
        let result = self.exec(&code, args);
        self.funcs.stack.pop();
        result
    }

    /// Whether the current native frame lies below the stack floor.
    #[inline]
    pub fn stack_exhausted(&self) -> bool {
        let marker = 0u8;
        (&raw const marker as usize) < self.funcs.guard.floor && !self.funcs.guard.overflowing
    }

    /// Limits the calls below the caller on the running thread to `size` bytes of native stack
    /// and `size` bytes of frame stack; deeper calls throw `StackOverflowError`.
    pub fn limit_stack(&mut self, size: usize) {
        let floor = crate::stack::approximate_sp().saturating_sub(size);
        self.funcs.guard.floor = self.funcs.guard.floor.max(floor);
        self.frames.limit(size);
    }
}
