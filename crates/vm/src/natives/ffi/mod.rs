//! Calls into C functions found with `dlsym`, for non-variadic signatures of up to eight
//! integer and eight floating-point arguments passed in registers; in portable mode, the C
//! functions the VM implements in Rust instead.

#[cfg(portable)]
mod atomics;
pub mod clock;
#[cfg(not(portable))]
mod dl;
#[cfg(not(portable))]
mod faults;
#[cfg(portable)]
mod heap_externs;
#[cfg(portable)]
mod portable;
#[cfg(not(portable))]
mod sigint;
#[cfg(portable)]
mod table;
#[cfg(not(portable))]
pub mod variadic;

#[cfg(not(portable))]
pub use dl::{extern_fn, load_runtime, symbol, symbol_at};
#[cfg(not(portable))]
pub use faults::watch_faults;
#[cfg(portable)]
pub use portable::{
    errno, exit_immediately, extern_fn, load_runtime, set_errno, symbol, symbol_at, take_sigint, variable,
    variadic, watch_faults, watch_sigint,
};

/// Returns the address of the C variable `name`.
#[cfg(not(portable))]
pub fn variable(_: &mut Vm, name: &str) -> Option<usize> {
    symbol(name)
}
#[cfg(not(portable))]
pub use sigint::{take_sigint, watch_sigint};

use crate::Vm;
use crate::interp::Flow;
use nir::{DefnKind, GlobalId, Type};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Class {
    Int { bits: u32, signed: bool },
    Float,
    Double,
}

#[cfg(not(portable))]
impl Class {
    /// `v`, a zero-extended value of this class, as the C ABI passes it in a register:
    /// narrow signed integers sign-extended.
    fn widen(self, v: u64) -> u64 {
        match self {
            Class::Int { bits: 8, signed: true } => v as i8 as i64 as u64,
            Class::Int { bits: 16, signed: true } => v as i16 as i64 as u64,
            _ => v,
        }
    }

    /// A register value returned by C, zero-extended from this class's width.
    fn narrow(self, v: u64) -> u64 {
        match self {
            Class::Int { bits, .. } if bits < 64 => v & ((1 << bits) - 1),
            _ => v,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Foreign {
    pub addr: usize,
    pub args: Vec<Class>,
    pub ret: Class,
    /// Declared `blocking`: the call may wait for I/O or other threads.
    pub blocking: bool,
}

fn class(ty: &Type) -> Option<Class> {
    match ty {
        Type::Float => Some(Class::Float),
        Type::Double => Some(Class::Double),
        Type::Vararg | Type::StructValue(_) | Type::ArrayValue(..) => None,
        Type::Bool => Some(Class::Int { bits: 8, signed: false }),
        Type::Byte => Some(Class::Int { bits: 8, signed: true }),
        Type::Char => Some(Class::Int { bits: 16, signed: false }),
        Type::Short => Some(Class::Int { bits: 16, signed: true }),
        Type::Int => Some(Class::Int { bits: 32, signed: true }),
        _ => Some(Class::Int { bits: 64, signed: false }),
    }
}

/// Ends the process at once with `code`, without running exit handlers.
#[cfg(not(portable))]
pub fn exit_immediately(code: i32) -> ! {
    // SAFETY: `_exit` has no preconditions; it never returns.
    unsafe { libc::_exit(code) }
}

/// The C function `name` declared by `g`, if the process can find and call it.
pub fn resolve(vm: &mut Vm, g: GlobalId, name: &str) -> Option<Foreign> {
    let defn = vm.world.defn(g).ok()?;
    let DefnKind::Declare { ty } = defn.kind else { return None };
    let blocking = defn.attrs.iter().any(|a| matches!(a, nir::Attr::Extern { blocking: true }))
        && !name.starts_with("pthread_");
    foreign(&vm.world.pool, ty, symbol(name)?).map(|f| Foreign { blocking, ..f })
}

/// A call of the C function at `addr` with function type `ty`, if its signature fits the
/// registers this module passes.
pub fn foreign(pool: &nir::Pool, ty: nir::TypeId, addr: usize) -> Option<Foreign> {
    let Type::Function(args, ret) = pool.ty(ty) else { return None };
    let args: Vec<Class> = args.iter().map(|t| class(pool.ty(*t))).collect::<Option<_>>()?;
    let ret = class(pool.ty(*ret))?;
    let ints = args.iter().filter(|c| matches!(c, Class::Int { .. })).count();
    (ints <= 8 && args.len() - ints <= 8).then_some(Foreign { addr, args, ret, blocking: false })
}

#[cfg(all(not(portable), target_os = "macos"))]
fn errno_location() -> *mut i32 {
    // SAFETY: `__error` returns the calling thread's errno cell and has no preconditions.
    unsafe { libc::__error() }
}

#[cfg(all(not(portable), not(target_os = "macos")))]
fn errno_location() -> *mut i32 {
    // SAFETY: `__errno_location` returns the calling thread's errno cell and has no preconditions.
    unsafe { libc::__errno_location() }
}

#[cfg(not(portable))]
pub fn errno() -> i32 {
    // SAFETY: the errno cell of the calling thread is always valid to read.
    unsafe { *errno_location() }
}

#[cfg(not(portable))]
pub fn set_errno(v: i32) {
    // SAFETY: the errno cell of the calling thread is always valid to write.
    unsafe { *errno_location() = v }
}

#[cfg(not(portable))]
type IntFn =
    extern "C" fn(u64, u64, u64, u64, u64, u64, u64, u64, f64, f64, f64, f64, f64, f64, f64, f64) -> u64;
#[cfg(not(portable))]
type FloatFn =
    extern "C" fn(u64, u64, u64, u64, u64, u64, u64, u64, f64, f64, f64, f64, f64, f64, f64, f64) -> f64;

#[cfg(portable)]
pub fn call(_: &Foreign, _: &[u64]) -> Flow {
    Err(crate::VmError::Unsupported("C calls in portable mode".into()).into())
}

#[cfg(not(portable))]
pub fn call(f: &Foreign, values: &[u64]) -> Flow {
    let (mut ints, mut floats) = ([0u64; 8], [0f64; 8]);
    let (mut ni, mut nf) = (0, 0);
    for (&c, &v) in f.args.iter().zip(values) {
        match c {
            Class::Int { .. } => {
                if crate::interp::is_func_ref(v) {
                    let what = "a function C cannot call (floating-point signature or no free slot)";
                    return Err(crate::VmError::Unsupported(format!("passing {what} to C")).into());
                }
                ints[ni] = c.widen(v);
                ni += 1;
            }
            Class::Float | Class::Double => {
                floats[nf] = f64::from_bits(v);
                nf += 1;
            }
        }
    }
    let [a, b, c, d, e, g, h, i] = ints;
    let [p, q, r, s, t, u, w, x] = floats;
    match f.ret {
        Class::Int { .. } => {
            // SAFETY: `addr` is a C function whose register arguments are all covered by the
            // sixteen passed here; extra registers are ignored by the callee.
            let fun: IntFn = unsafe { std::mem::transmute(f.addr) };
            Ok(f.ret.narrow(fun(a, b, c, d, e, g, h, i, p, q, r, s, t, u, w, x)))
        }
        Class::Float | Class::Double => {
            // SAFETY: as above, for a function returning in the floating-point register.
            let fun: FloatFn = unsafe { std::mem::transmute(f.addr) };
            let out = fun(a, b, c, d, e, g, h, i, p, q, r, s, t, u, w, x);
            Ok(match f.ret {
                Class::Float => (out.to_bits() as u32) as u64,
                _ => out.to_bits(),
            })
        }
    }
}
