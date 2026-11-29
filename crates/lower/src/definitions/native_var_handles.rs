// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/NirDefinitions.scala
//! What Scala Native's rewrite of `VarHandle`s on fields refers to (nscplugin's `VarHandle*`,
//! `RuntimeVarHandle*` and `NativeVarHandle*` definitions).

use super::{member, package};
use tasty::{Kind, SymbolId, Universe};

/// The JDK's `MethodHandles` and `VarHandle` members and Scala Native's runtime half of field
/// `VarHandle`s.
#[derive(Clone, Copy)]
pub struct NativeVarHandles {
    /// The class of `MethodHandles`'s static members, its `lookup` and `privateLookupIn`.
    pub method_handles: SymbolId,
    pub lookup: SymbolId,
    pub private_lookup_in: SymbolId,
    /// `MethodHandles.Lookup.findVarHandle` and `findStaticVarHandle`.
    pub find_var_handle: SymbolId,
    pub find_static_var_handle: SymbolId,
    /// The class `java.lang.invoke.VarHandle`.
    pub var_handle: SymbolId,
    /// The object `Intrinsics` and its `classFieldRawPtr`.
    pub intrinsics: SymbolId,
    pub class_field_raw_ptr: SymbolId,
    /// The class `RawPtr`.
    pub raw_ptr: SymbolId,
    /// The trait `NativeVarHandle.FieldBinding`.
    pub field_binding: SymbolId,
    /// The object `scala.scalanative.runtime.VarHandle` and its class, of the handles' factories.
    pub factories: SymbolId,
    pub factories_class: SymbolId,
    /// The trait `NativeVarHandle`, of the typed accesses.
    pub native: SymbolId,
    /// The classes of the objects `NativeVarHandle.AccessOperation`, `MemoryOrder` and
    /// `BitwiseOperation`, of the protocol's constants.
    pub access_operation: SymbolId,
    pub memory_order: SymbolId,
    pub bitwise_operation: SymbolId,
    /// The object `BoxesRunTime` and the class of its static members, if the library has them
    /// as TASTy or JDK stubs.
    pub boxes: Option<(SymbolId, SymbolId)>,
}

impl NativeVarHandles {
    /// Finds the members in the JDK's classes and Scala Native's library (nscplugin's
    /// `NirDefinitions`): `MethodHandles` and `VarHandle` among the JDK's, `Intrinsics`,
    /// `RawPtr`, `NativeVarHandle` with its protocol objects and the factories of
    /// `scala.scalanative.runtime.VarHandle` among javalib's and nativelib's, `BoxesRunTime` if
    /// there. Fails for a library before Scala Native 0.5.13, which lacks the runtime half.
    pub fn new(u: &mut Universe) -> Result<NativeVarHandles, String> {
        let invoke = package(u, "java.lang.invoke")?;
        let method_handles = member(u, invoke, "MethodHandles", Kind::Val)?;
        let statics = u.module_class(method_handles).ok_or("MethodHandles's class missing")?;
        let lookup_class = member(u, statics, "Lookup", Kind::Class)?;
        let runtime = package(u, "scala.scalanative.runtime")?;
        let intrinsics = member(u, runtime, "Intrinsics", Kind::Val)?;
        let intrinsics_class = module_class(u, intrinsics)?;
        let factories = member(u, runtime, "VarHandle", Kind::Val)?;
        let native_module = member(u, runtime, "NativeVarHandle", Kind::Val)?;
        let native_module = module_class(u, native_module)?;
        let mut protocol = |name| member(u, native_module, name, Kind::Val).and_then(|m| module_class(u, m));
        let (access_operation, memory_order, bitwise_operation) =
            (protocol("AccessOperation")?, protocol("MemoryOrder")?, protocol("BitwiseOperation")?);
        let boxes = member(u, package(u, "scala.runtime")?, "BoxesRunTime", Kind::Val).ok();
        let boxes = boxes.and_then(|b| Some((b, u.module_class(b)?)));
        Ok(NativeVarHandles {
            method_handles,
            lookup: member(u, statics, "lookup", Kind::Def)?,
            private_lookup_in: member(u, statics, "privateLookupIn", Kind::Def)?,
            find_var_handle: member(u, lookup_class, "findVarHandle", Kind::Def)?,
            find_static_var_handle: member(u, lookup_class, "findStaticVarHandle", Kind::Def)?,
            var_handle: member(u, invoke, "VarHandle", Kind::Class)?,
            intrinsics,
            class_field_raw_ptr: member(u, intrinsics_class, "classFieldRawPtr", Kind::Def)?,
            raw_ptr: member(u, runtime, "RawPtr", Kind::Class)?,
            field_binding: member(u, native_module, "FieldBinding", Kind::Class)?,
            factories,
            factories_class: module_class(u, factories)?,
            native: member(u, runtime, "NativeVarHandle", Kind::Class)?,
            access_operation,
            memory_order,
            bitwise_operation,
            boxes,
        })
    }
}

fn module_class(u: &mut Universe, module: SymbolId) -> Result<SymbolId, String> {
    u.module_class(module).ok_or_else(|| format!("{}'s class missing", u.full_name(module)))
}
