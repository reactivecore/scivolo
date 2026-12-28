//! Functions implemented outside NIR: C externs, link-time properties and VM overrides of
//! runtime methods.

mod callback;
mod expansions;
mod ffi;
mod gc;
mod java_fields;
mod java_reflect;
mod java_thread;
mod junit;
mod llvm;
mod output;
mod parking;
mod quotes;
mod reflect;
mod reload;
mod repl;
mod replace;
mod resources;
mod runtime;
mod services;
mod threads;
mod unwind;

pub use callback::Callbacks;
pub use expansions::{FailedModules, UNSUPPORTED};
pub use ffi::clock;
pub use ffi::{
    Foreign, call as call_c_function, errno, exit_immediately, load_runtime, set_errno, symbol, symbol_at,
    take_sigint, watch_faults, watch_sigint,
};
pub use output::Written;
pub use parking::ParkedMacro;
pub use quotes::{CYCLIC, Expansions, Hole, MacroArg, QuoteHost, Reflected};
pub use resources::{Resources, embedded_content, embedded_resources};
pub use runtime::{THREAD_INFO_INITIALIZED, thread_info};
pub use services::{constructible, is_load, provider_error, provider_names};
pub use threads::interrupt_thread;
pub use unwind::{StackWalk, element_ip_index, element_names, element_position, may_build_throwable};

use crate::error::{Gap, Link};
use crate::interp::Flow;
use crate::interp::code::Num;
use crate::linktime;
use crate::{Vm, VmError};
use nir::{DefnKind, GlobalId, Type, demangle};

pub type NativeFn = fn(&mut Vm, &[u64]) -> Flow;

pub enum Native {
    Rust(NativeFn),
    C(ffi::Foreign),
    Property(String),
    /// A new instance of the class, made with its constructor without parameters, as a provider
    /// of the service class.
    New(GlobalId, crate::class::ClassId),
}

impl Native {
    pub fn call(&self, vm: &mut Vm, args: &[u64]) -> Flow {
        match self {
            #[cfg(portable)]
            Native::Rust(f) => {
                vm.heap.pin();
                let result = f(vm, args);
                vm.heap.unpin();
                result
            }
            #[cfg(not(portable))]
            Native::Rust(f) => f(vm, args),
            Native::C(f) if f.blocking => vm.call_blocking(f, args),
            Native::C(f) => ffi::call(f, args).map_err(|g| vm.gap(g).into()),
            Native::Property(name) => vm.property_value(name),
            #[cfg(portable)]
            Native::New(class, service) => {
                vm.heap.pin();
                let result = services::instantiate(vm, *class, *service);
                vm.heap.unpin();
                result
            }
            #[cfg(not(portable))]
            Native::New(class, service) => services::instantiate(vm, *class, *service),
        }
    }
}

impl Vm {
    /// Calls the C function at `addr`, whose NIR function type is `ty`.
    pub fn call_c(&mut self, addr: usize, ty: nir::TypeId, args: &[u64]) -> Flow {
        match ffi::foreign(&self.world.pool, ty, addr) {
            Some(f) => ffi::call(&f, args).map_err(|g| self.gap(g).into()),
            None => Err(VmError::Link(Link::CFunctionPointer(addr)).into()),
        }
    }

    /// Calls variadic C function `g` with `args` and their numeric kinds.
    pub fn call_variadic(&mut self, g: GlobalId, args: &[(u64, Num)], ret: Num) -> Flow {
        let (addr, named) = match self.variadics.get(&g) {
            Some(&cached) => cached,
            None => {
                let defn = self.world.defn(g)?;
                let found = match (&defn.kind, self.world.pool.member_sig(g).and_then(demangle::extern_name))
                {
                    (DefnKind::Declare { ty }, Some(name)) => match self.world.pool.ty(*ty) {
                        Type::Function(params, _) => {
                            let fixed = params
                                .iter()
                                .take_while(|t| !matches!(self.world.pool.ty(**t), Type::Vararg));
                            ffi::symbol(&name).map(|addr| (addr, fixed.count()))
                        }
                        _ => None,
                    },
                    _ => None,
                };
                let Some(found) = found else {
                    return Err(VmError::Link(Link::Native(self.world.name(g))).into());
                };
                self.variadics.insert(g, found);
                found
            }
        };
        if let Some(result) = ffi::variadic::call(addr, named, args, ret) {
            return Ok(result);
        }
        let kinds: Vec<String> = args.iter().map(|(_, n)| format!("{n:?}")).collect();
        let sig = format!("{} with ({}) -> {ret:?}", self.world.name(g), kinds.join(", "));
        Err(self.gap(Gap::Variadic(sig)).into())
    }

    /// The address of the C variable declared by `g`.
    pub fn extern_variable(&mut self, g: GlobalId) -> Result<usize, VmError> {
        let sig = self.world.pool.member_sig(g).unwrap_or_default();
        demangle::extern_name(sig)
            .and_then(|name| ffi::variable(self, &name))
            .ok_or_else(|| VmError::Link(Link::ExternVariable(self.world.name(g))))
    }

    /// The native implementation of `g`, if the VM provides one.
    pub fn native(&mut self, g: GlobalId) -> Option<Native> {
        let sig = self.world.pool.member_sig(g)?;
        if let Some(name) = demangle::extern_name(sig) {
            return match runtime::extern_fn(&name) {
                Some(f) => Some(Native::Rust(f)),
                None => ffi::resolve(self, g, &name).map(Native::C),
            };
        }
        let owner = self.world.pool.top_name(g);
        if let Some(f) = crate::quirks::method(self.quotes.quirks, owner, sig) {
            return Some(Native::Rust(f));
        }
        if let Some(prop) = linktime::method_name(sig).and_then(|m| linktime::accessor_property(owner, m)) {
            return Some(Native::Property(prop));
        }
        runtime::method(owner, sig).map(Native::Rust)
    }
}
