//! The `izumi-reflect` quirk: izumi-reflect's `UncheckedNonOverloadedSelectable.applyDynamic`,
//! which calls dotty compiler members by Java reflection, answered by the overlay's
//! `IzumiReflectQuirk` from the VM's quotes implementation.

use crate::interp::Flow;
use crate::natives::NativeFn;

const SELECTABLE: &str = "izumi.reflect.dottyreflection.ReflectionUtil$UncheckedNonOverloadedSelectable$";
const APPLY_DYNAMIC: &str = "D22applyDynamic$extensionL16java.lang.ObjectL16java.lang.String\
L30scala.collection.immutable.SeqL30scala.collection.immutable.SeqL16java.lang.ObjectEO";

const HELPER: &str = "scala.quoted.runtime.impl.IzumiReflectQuirk$";
const HELPER_APPLY: &str = "D12applyDynamicL16java.lang.ObjectL16java.lang.StringL30scala.collection.immutable.SeqL16java.lang.ObjectEO";

/// Finds the native of the quirk for method `sig` of `owner`: izumi's `applyDynamic`.
pub fn method(owner: &str, sig: &str) -> Option<NativeFn> {
    (owner == SELECTABLE && sig == APPLY_DYNAMIC).then_some(apply_dynamic as NativeFn)
}

/// `applyDynamic(selectable, name, paramTypes, args)` as `IzumiReflectQuirk.applyDynamic(selectable, name, args)`.
fn apply_dynamic(vm: &mut crate::Vm, args: &[u64]) -> Flow {
    let helper = vm.world.top(HELPER);
    let module = vm.module(helper)? as u64;
    let apply = vm.world.member(helper, HELPER_APPLY);
    vm.call_global(apply, &[module, args[1], args[2], args[4]])
}
