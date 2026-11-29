// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/NirDefinitions.scala
//! What Scala Native's bindings of a field's address refer to, and its atomic field updaters'
//! factories (nscplugin's `Intrinsics_classFieldRawPtr`, `RuntimePackage_fromRawPtr` and
//! `AtomicFieldUpdater*` definitions).

use super::{member, package};
use tasty::{Kind, SymbolId, Universe};

/// `Intrinsics.classFieldRawPtr` and its result class.
#[derive(Clone, Copy)]
pub struct FieldPtr {
    /// The object `Intrinsics` and its `classFieldRawPtr`.
    pub intrinsics: SymbolId,
    pub class_field_raw_ptr: SymbolId,
    /// The class `RawPtr`.
    pub raw_ptr: SymbolId,
}

impl FieldPtr {
    /// Finds `Intrinsics.classFieldRawPtr` and `RawPtr` in nativelib.
    pub fn new(u: &mut Universe) -> Result<FieldPtr, String> {
        let runtime = package(u, "scala.scalanative.runtime")?;
        let intrinsics = member(u, runtime, "Intrinsics", Kind::Val)?;
        let intrinsics_class = module_class(u, intrinsics)?;
        Ok(FieldPtr {
            intrinsics,
            class_field_raw_ptr: member(u, intrinsics_class, "classFieldRawPtr", Kind::Def)?,
            raw_ptr: member(u, runtime, "RawPtr", Kind::Class)?,
        })
    }
}

/// Scala Native's runtime half of atomic field updaters.
#[derive(Clone, Copy)]
pub struct FieldUpdaters {
    pub field_ptr: FieldPtr,
    /// The object `scala.scalanative.runtime.package` and its class, of `fromRawPtr`.
    pub runtime_package: (SymbolId, SymbolId),
    /// The class of the object `scala.scalanative.runtime.AtomicFieldUpdater`, of the factories.
    pub factories_class: SymbolId,
}

impl FieldUpdaters {
    /// Finds the members in nativelib and javalib. Fails for a library before Scala Native
    /// 0.5.13, which lacks the factories.
    pub fn new(u: &mut Universe) -> Result<FieldUpdaters, String> {
        let runtime = package(u, "scala.scalanative.runtime")?;
        let runtime_package = member(u, runtime, "package", Kind::Val)?;
        let factories = member(u, runtime, "AtomicFieldUpdater", Kind::Val)?;
        Ok(FieldUpdaters {
            field_ptr: FieldPtr::new(u)?,
            runtime_package: (runtime_package, module_class(u, runtime_package)?),
            factories_class: module_class(u, factories)?,
        })
    }
}

/// The class of object `module`.
pub fn module_class(u: &mut Universe, module: SymbolId) -> Result<SymbolId, String> {
    u.module_class(module).ok_or_else(|| format!("{}'s class missing", u.full_name(module)))
}
