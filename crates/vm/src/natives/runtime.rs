//! Rust implementations of C runtime externs and of runtime methods the VM replaces.

use super::NativeFn;
use crate::interp::Flow;
use crate::{Vm, heap};

/// The C name of the Scala function a new thread runs, `NativeThread.threadEntryPoint`.
const THREAD_ENTRY: &str = "scalanative_NativeThread_start";

/// The bytes of the part of C's `ThreadInfo` Scala code reads (`NativeThread.ThreadInfo`).
const THREAD_INFO_SIZE: usize = 48;

/// Where `ThreadInfo.isInitialized` is.
pub const THREAD_INFO_INITIALIZED: usize = 41;

/// The VM's one `ThreadInfo`, which all its threads share: the VM keeps stack bounds itself,
/// Scala code only marks it initialized.
pub fn thread_info(vm: &mut Vm) -> usize {
    if vm.thread_info == 0 {
        vm.thread_info = vm.heap.permanent(THREAD_INFO_SIZE, heap::Blob::Data);
    }
    vm.thread_info
}

pub fn extern_fn(name: &str) -> Option<NativeFn> {
    let f: NativeFn = match name {
        "scalanative_currentThread" => |vm, _| Ok(heap::read(vm.thread)),
        "scalanative_currentNativeThread" => |vm, _| Ok(heap::read(vm.thread + 8)),
        "scalanative_assignCurrentThread" => assign_thread,
        "scalanative_currentThreadInfo" => |vm, _| Ok(thread_info(vm) as u64),
        "scalanative_NativeThread_start_fn" => |vm, _| {
            let owner = vm.world.top("scala.scalanative.runtime.NativeThread$");
            let entry = vm.world.member(owner, &format!("C{}{THREAD_ENTRY}", THREAD_ENTRY.len()));
            vm.global_value(entry)
        },
        "scalanative_StackOverflowGuards_setup" => |_, _| {
            super::ffi::watch_faults().map_err(crate::VmError::Host)?;
            Ok(0)
        },
        "scalanative_setupCurrentThreadInfo"
        | "scalanative_StackOverflowGuards_reset"
        | "scalanative_StackOverflowGuards_close"
        | "scalanative_StackOverflowGuards_size"
        | "scalanative_Throwable_sizeOfExceptionWrapper" => |_, _| Ok(0),
        _ => {
            return super::llvm::intrinsic(name)
                .or_else(|| super::resources::extern_fn(name))
                .or_else(|| super::gc::extern_fn(name))
                .or_else(|| super::unwind::extern_fn(name))
                .or_else(|| super::threads::extern_fn(name))
                .or_else(|| super::junit::extern_fn(name))
                .or_else(|| super::ffi::extern_fn(name));
        }
    };
    Some(f)
}

fn assign_thread(vm: &mut Vm, args: &[u64]) -> Flow {
    heap::write(vm.thread, args[0]);
    heap::write(vm.thread + 8, args[1]);
    vm.set_native_thread(args[1] as usize);
    Ok(0)
}

pub fn method(owner: &str, sig: &str) -> Option<NativeFn> {
    let f: NativeFn = match (owner, sig) {
        ("java.lang.Class$", "D7forNameL16java.lang.StringL15java.lang.ClassEO") => class_for_name,
        ("scala.scalanative.runtime.Intrinsics$", "D12multiplyHighjjjEO") => {
            |_, args| Ok((((args[1] as i64 as i128) * (args[2] as i64 as i128)) >> 64) as u64)
        }
        ("scala.scalanative.runtime.Intrinsics$", "D20unsignedMultiplyHighjjjEO") => {
            |_, args| Ok((((args[1] as u128) * (args[2] as u128)) >> 64) as u64)
        }
        _ => {
            return super::services::method(owner, sig)
                .or_else(|| super::unwind::method(owner, sig))
                .or_else(|| super::threads::method(owner, sig))
                .or_else(|| super::repl::method(owner, sig))
                .or_else(|| super::quotes::method(owner, sig))
                .or_else(|| super::java_reflect::method(owner, sig));
        }
    };
    Some(f)
}

/// `Class.forName(name)`: the class, module or trait `name` on the classpath, linked and
/// initialized, else `ClassNotFoundException`.
fn class_for_name(vm: &mut Vm, args: &[u64]) -> Flow {
    if args[1] == 0 {
        return vm.null_pointer();
    }
    let name = vm.read_string(args[1] as usize)?;
    let well_formed = !name.contains(['/', '[']) && name.split('.').all(|part| !part.is_empty());
    if !well_formed {
        return vm.throw_new_with("java.lang.ClassNotFoundException", &name);
    }
    let g = vm.world.top(&name);
    let is_class = vm.world.defn(g).is_ok_and(|d| {
        matches!(
            d.kind,
            nir::DefnKind::Class { .. } | nir::DefnKind::Module { .. } | nir::DefnKind::Trait { .. }
        )
    });
    if !is_class {
        return vm.throw_new_with("java.lang.ClassNotFoundException", &name);
    }
    let cls = vm.link(g)?;
    Ok(vm.class(cls).rtti as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classpath::Classpath;
    use crate::classpath::tests::library_jars;
    use crate::member_table::{Table, build};

    /// The methods of library classes `method` replaces, one `top-level signature` per line.
    const OVERRIDDEN: &str = include_str!("overridden.txt");

    #[test]
    fn overridden_methods_are_in_the_library() {
        let Some(jars) = library_jars() else { return };
        let mut library = Classpath::open(&jars).unwrap();
        let mut found = Vec::new();
        for top in library.tops_ending("") {
            let data = library.find(&top).expect("a listed file").data;
            let Some(table) = build(&data, &top) else { continue };
            let table = Table(Box::leak(table.into_boxed_slice()));
            let overridden = table.members().filter(|(sig, ..)| method(&top, sig).is_some());
            found.extend(overridden.map(|(sig, ..)| format!("{top} {sig}")));
        }
        found.sort();

        let listed: Vec<&str> = OVERRIDDEN.lines().collect();

        assert_eq!(found, listed, "library methods the VM replaces and natives/overridden.txt");
    }
}
