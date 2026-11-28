// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   tools/src/main/scala/scala/scalanative/codegen/RuntimeTypeInformation.scala
//   tools/src/main/scala/scala/scalanative/codegen/FieldLayout.scala
//   tools/src/main/scala/scala/scalanative/codegen/Metadata.scala
//! The parts of class metadata computed from a class and its ancestors: flags, traits,
//! lineage and reference map.

use super::PRIMITIVES;
use super::itable::{class_key, trait_key};
use crate::class::{ClassId, Kind};
use crate::heap::{self, Blob};
use crate::layout::OBJECT_HEADER;
use crate::{Vm, VmError};
use nir::Type;

const RUNTIME: &str = "scala.scalanative.runtime.";
const REFERENCE: &str = "java.lang.ref.Reference";
const IS_INTERFACE: i32 = 1;
const IS_PRIMITIVE: i32 = 1 << 1;
const IS_ARRAY: i32 = 1 << 2;
const ARRAY_SCAN_REFERENCES: i32 = 1 << 3;
const ARRAY_SCAN_CONSERVATIVE: i32 = 2 << 3;
const REFERENCE_KIND_SHIFT: i32 = 5;
const HAS_OBJECT_TRACER: i32 = 1 << 7;
const TRAIT_KEY_SHIFT: i32 = 8;
const TRAIT_KEY_MASK: i32 = 0xff_ffff;
const ARRAY_DIMENSIONS_SHIFT: i32 = 8;
const CLASS_KEY_SHIFT: i32 = 16;
/// The element class of each array class (`Type.arrayToType`), `BlobArray`'s included.
const COMPONENTS: [(&str, &str); 10] = [
    ("BooleanArray", "PrimitiveBoolean"),
    ("CharArray", "PrimitiveChar"),
    ("ByteArray", "PrimitiveByte"),
    ("ShortArray", "PrimitiveShort"),
    ("IntArray", "PrimitiveInt"),
    ("LongArray", "PrimitiveLong"),
    ("FloatArray", "PrimitiveFloat"),
    ("DoubleArray", "PrimitiveDouble"),
    ("ObjectArray", "java.lang.Object"),
    ("BlobArray", "PrimitiveByte"),
];

/// The name `Class.getName` reports for class `name`.
pub fn java_name(name: &str) -> &str {
    let short = name.strip_prefix(RUNTIME).unwrap_or("");
    match PRIMITIVES.iter().find(|(p, _)| *p == short) {
        Some((_, java)) => java,
        None if short == "BoxedUnit$" => "scala.runtime.BoxedUnit",
        None => name,
    }
}

/// The interfaces Scala Native 0.5.12 reported for a class with `parent` and direct `traits`:
/// the traits neither the parent nor another direct trait extends; for an array class, the
/// traits of `runtime.Array` (`array_traits`) in reverse. `extends(a, b)`: whether `a` is or
/// extends `b`.
pub fn interfaces(
    parent: Option<u32>,
    traits: &[u32],
    array_traits: Option<&[u32]>,
    extends: impl Fn(u32, u32) -> bool,
) -> Vec<u32> {
    if let Some(array_traits) = array_traits {
        return array_traits.iter().rev().copied().collect();
    }
    let implied =
        |t: u32| parent.is_some_and(|p| extends(p, t)) || traits.iter().any(|&u| u != t && extends(u, t));
    traits.iter().copied().filter(|&t| !implied(t)).collect()
}

impl Vm {
    /// The flags of `id` (`RuntimeTypeInformation.Flags`).
    pub fn rtti_flags(&mut self, id: ClassId) -> Result<i32, VmError> {
        let mangled = self.world.pool.mangle(self.class(id).name);
        if self.class(id).kind == Kind::Trait {
            return Ok(IS_INTERFACE | (trait_key(&mangled) & TRAIT_KEY_MASK) << TRAIT_KEY_SHIFT);
        }
        let lineage = self.lineage(id);
        let at = |vm: &Self, depth: usize| lineage.get(depth).map(|&c| vm.class_name(c).to_owned());
        let name = self.class_name(id).to_owned();
        let short = name.strip_prefix(RUNTIME).unwrap_or("");
        let mut flags = class_key(&mangled) << CLASS_KEY_SHIFT;
        if PRIMITIVES.iter().any(|(p, _)| *p == short) {
            flags |= IS_PRIMITIVE;
        }
        if at(self, 1).as_deref() == Some("scala.scalanative.runtime.Array") {
            flags |= IS_ARRAY | 1 << ARRAY_DIMENSIONS_SHIFT;
            flags |= match short {
                "ObjectArray" => ARRAY_SCAN_REFERENCES,
                "BlobArray" => ARRAY_SCAN_CONSERVATIVE,
                _ => 0,
            };
        }
        if at(self, 1).as_deref() == Some(REFERENCE) {
            let kind = [
                "java.lang.ref.WeakReference",
                "java.lang.ref.SoftReference",
                "java.lang.ref.PhantomReference",
            ]
            .iter()
            .position(|k| at(self, 2).as_deref() == Some(*k));
            flags |= kind.map_or(0, |k| (k as i32 + 1) << REFERENCE_KIND_SHIFT);
        }
        if short == "SuspendedStacks" {
            flags |= HAS_OBJECT_TRACER;
        }
        Ok(flags)
    }

    /// The superclasses of `id` from the root, then `id` itself.
    pub fn lineage(&self, id: ClassId) -> Vec<ClassId> {
        let mut out: Vec<ClassId> = std::iter::successors(Some(id), |&c| self.class(c).parent).collect();
        out.reverse();
        out
    }

    /// Every trait `id` implements but itself, ordered by mangled name (`Metadata.interfaces`).
    pub fn all_traits(&self, id: ClassId) -> Vec<ClassId> {
        let pool = &self.world.pool;
        let mut traits: Vec<(Vec<u16>, ClassId)> = (self.class(id).ancestors.iter())
            .filter(|&&a| a != id && self.class(a).kind == Kind::Trait)
            .map(|&a| (pool.mangle(self.class(a).name).encode_utf16().collect(), a))
            .collect();
        traits.sort();
        traits.into_iter().map(|(_, t)| t).collect()
    }

    /// The reference map of `id`'s instances: reference field offsets but the referent of a
    /// `java.lang.ref.Reference`, -1, `unsafe.Ptr`'s raw pointer offsets, -1; for an array class
    /// the metadata of its element class; for `runtime.Array` null.
    pub fn reference_map_or_component(&mut self, id: ClassId) -> Result<usize, VmError> {
        let name = self.class_name(id).to_owned();
        let short = name.strip_prefix(RUNTIME).unwrap_or("");
        if short == "Array" {
            return Ok(0);
        }
        if let Some((_, elem)) = COMPONENTS.iter().find(|(a, _)| *a == short) {
            let elem = if elem.contains('.') { elem.to_string() } else { format!("{RUNTIME}{elem}") };
            let elem = self.link_top(&elem)?;
            return Ok(self.class(elem).rtti);
        }
        let reference = self.world.top(REFERENCE);
        let referent = self.world.member(reference, "F21_gc_modified_referentO");
        let boxed_ptr = name == "scala.scalanative.unsafe.Ptr";
        let pool = &self.world.pool;
        let (mut strong, mut raw) = (Vec::new(), Vec::new());
        for (&f, field) in &self.class(id).fields {
            match pool.ty(field.ty) {
                _ if f == referent && field.offset != OBJECT_HEADER => {
                    return Err(VmError::Unsupported(format!(
                        "the referent of {name} does not follow the header"
                    )));
                }
                _ if f == referent => {}
                Type::Ref { .. } | Type::Array { .. } | Type::Null | Type::Unit => {
                    strong.push(field.offset as i32)
                }
                Type::Ptr if boxed_ptr => raw.push(field.offset as i32),
                _ => {}
            }
        }
        strong.sort_unstable();
        raw.sort_unstable();
        let offsets: Vec<i32> = strong.into_iter().chain([-1]).chain(raw).chain([-1]).collect();
        let addr = self.heap.permanent(4 * offsets.len(), Blob::Data);
        for (i, o) in offsets.iter().enumerate() {
            heap::write(addr + 4 * i, *o);
        }
        Ok(addr)
    }
}
