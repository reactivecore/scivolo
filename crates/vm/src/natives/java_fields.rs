//! The natives of `scivolo.Reflection` in the overlay that back `Class.getField`.

use super::NativeFn;
use super::java_reflect::JDK_PACKAGES;
use crate::class::ClassId;
use crate::interp::Flow;
use crate::{LoadError, Vm};
use nir::DefnKind;

/// The Java classes and interfaces without public fields that Scala classes inherit.
const WITHOUT_FIELDS: [&str; 5] = [
    "java.lang.Object",
    "java.lang._Object",
    "java.lang.Comparable",
    "java.lang.Cloneable",
    "java.io.Serializable",
];

/// The packages and classes of Scala's library with public fields on the JVM: its Java classes and
/// those with specialized fields.
const LIBRARY_WITH_FIELDS: [&str; 6] = [
    "scala.runtime.",
    "scala.collection.concurrent.",
    "scala.collection.ArrayOps$ArrayIterator",
    "scala.collection.ArrayOps$ReverseIterator",
    "scala.Tuple1",
    "scala.Tuple2",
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
/// `name` on the JVM; not known where `cls` or a class it inherits `may_have_field`, nor for a name
/// with a `$`, as lazy values make.
fn field_kind(vm: &mut Vm, args: &[u64]) -> Flow {
    let cls = vm.class_of_rtti(args[1] as usize);
    let name = vm.read_string(args[2] as usize)?;

    if name == MODULE_FIELD {
        let owner = vm.class(cls).name;
        let module = matches!(vm.world.defn(owner)?.kind, DefnKind::Module { .. });
        let is_jdk = is_of(vm.world.pool.top_name(owner), &JDK_PACKAGES);
        return Ok(if module && !is_jdk { MODULE_INSTANCE } else { NO_FIELD });
    }
    if name.contains('$') {
        return Ok(FIELD_NOT_KNOWN);
    }
    for id in vm.lookup_order(cls) {
        if may_have_field(vm, id, &name)? {
            return Ok(FIELD_NOT_KNOWN);
        }
    }
    Ok(NO_FIELD)
}

/// Determines whether class `id` itself may have the public field `name` on the JVM: a JDK or
/// library class with fields, an object with an object `name` in it, or a class whose companion has
/// a value `name`, which may be `@static`.
fn may_have_field(vm: &mut Vm, id: ClassId, name: &str) -> Flow<bool> {
    let class = vm.world.pool.top_name(vm.class(id).name).to_owned();
    if WITHOUT_FIELDS.contains(&class.as_str()) {
        return Ok(false);
    }
    if is_of(&class, &JDK_PACKAGES) || is_of(&class, &LIBRARY_WITH_FIELDS) {
        return Ok(true);
    }
    if class.ends_with('$') {
        let nested = vm.world.top(&format!("{class}{name}$"));
        return Ok(!matches!(vm.world.defn(nested), Err(LoadError::Missing(_))));
    }

    let companion = vm.world.top(&format!("{class}$"));
    let field = format!("F{}{name}", name.len());
    let fields = vm.world.fields(companion)?;
    Ok(fields.iter().any(|&f| vm.world.pool.member_sig(f).is_some_and(|s| s.starts_with(&field))))
}

fn is_of(class: &str, prefixes: &[&str]) -> bool {
    prefixes.iter().any(|p| class.starts_with(p))
}
