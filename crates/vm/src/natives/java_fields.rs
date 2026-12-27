//! The natives of `scivolo.Reflection` in the overlay that back `Class.getField`.

use super::NativeFn;
use super::java_reflect::JDK_PACKAGES;
use crate::Vm;
use crate::class::ClassId;
use crate::interp::Flow;
use nir::DefnKind;

/// The Java classes and interfaces without public fields that Scala classes inherit.
const WITHOUT_FIELDS: [&str; 5] = [
    "java.lang.Object",
    "java.lang._Object",
    "java.lang.Comparable",
    "java.lang.Cloneable",
    "java.io.Serializable",
];

/// The static field of an object's class that holds its instance.
const MODULE_FIELD: &str = "MODULE$";

/// `fieldKind` of a class without the field.
const NO_FIELD: u64 = 0;
/// `fieldKind` of an object's `MODULE_FIELD`.
const MODULE_INSTANCE: u64 = 1;
/// `fieldKind` of a field the JVM's class may have.
const FIELD_NOT_KNOWN: u64 = u32::MAX as u64;

/// Finds the native of `scivolo.Reflection` with signature `sig`.
pub fn method(sig: &str) -> Option<NativeFn> {
    let f: NativeFn = match sig {
        "D9fieldKindL15java.lang.ClassL16java.lang.StringiEO" => field_kind,
        "D8moduleOfL15java.lang.ClassL16java.lang.ObjectEO" => |vm, args| {
            let cls = vm.class_of_rtti(args[1] as usize);
            Ok(vm.module(vm.class(cls).name)? as u64)
        },
        _ => return None,
    };
    Some(f)
}

/// `fieldKind(cls, name)`: whether class `cls`, no array or primitive class, has a public field
/// `name` on the JVM; not known of a JDK class or one inheriting it, nor for a name with a `$`,
/// as lazy values make.
fn field_kind(vm: &mut Vm, args: &[u64]) -> Flow {
    let cls = vm.class_of_rtti(args[1] as usize);
    let name = vm.read_string(args[2] as usize)?;
    let is_jdk = |vm: &Vm, id: ClassId| {
        let class = vm.world.pool.top_name(vm.class(id).name);
        JDK_PACKAGES.iter().any(|p| class.starts_with(p)) && !WITHOUT_FIELDS.contains(&class)
    };

    if name == MODULE_FIELD {
        let owner = vm.class(cls).name;
        let module = matches!(vm.world.defn(owner)?.kind, DefnKind::Module { .. });
        return Ok(if module && !is_jdk(vm, cls) { MODULE_INSTANCE } else { NO_FIELD });
    }
    let inherited = vm.lookup_order(cls).into_iter().any(|id| is_jdk(vm, id));
    Ok(if inherited || name.contains('$') { FIELD_NOT_KNOWN } else { NO_FIELD })
}
