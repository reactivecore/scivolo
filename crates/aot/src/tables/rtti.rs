// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   tools/src/main/scala/scala/scalanative/codegen/RuntimeTypeInformation.scala
//   tools/src/main/scala/scala/scalanative/codegen/FieldLayout.scala
//! One class's metadata: a `java.lang.Class` instance laid out as Scala Native's runtime reads
//! it, followed by its class id range and, for a class, the tables of its calls (`dispatch`).

use super::{Program, dispatch};
use crate::R;
use crate::blob::Blob;
use crate::classes::{ClassId, Kind};
use crate::codegen::Decls;
use crate::reach::Reach;
use cranelift_module::{DataId, Linkage, Module};
use cranelift_object::ObjectModule;
use nir::{GlobalId, Type};
use vm::World;

const REFERENT: &str = "F21_gc_modified_referentO";

/// Finds the field of `java.lang.ref.Reference` that the collector clears.
pub fn referent(world: &mut World) -> GlobalId {
    let reference = world.top("java.lang.ref.Reference");
    world.member(reference, REFERENT)
}

/// A local data object named after `cls` and `suffix`, holding `blob`.
pub fn side_table(
    module: &mut ObjectModule,
    reach: &Reach,
    cls: ClassId,
    suffix: &str,
    blob: Blob,
) -> R<DataId> {
    let name = format!("_S{}.{suffix}", reach.world.pool.mangle(reach.classes.get(cls).name));
    let id = module.declare_data(&name, Linkage::Local, false, false).map_err(|e| e.to_string())?;
    blob.define(module, id)?;
    Ok(id)
}

/// Every trait `cls` implements but itself, ordered by mangled name (`Metadata.interfaces`).
fn all_traits(reach: &Reach, cls: ClassId) -> Vec<ClassId> {
    let (classes, pool) = (&reach.classes, &reach.world.pool);
    let mut traits: Vec<(Vec<u16>, ClassId)> = (classes.get(cls).ancestors.iter())
        .filter(|&&a| a != cls && classes.get(a).kind == Kind::Trait)
        .map(|&a| (pool.mangle(classes.get(a).name).encode_utf16().collect(), a))
        .collect();
    traits.sort();
    traits.into_iter().map(|(_, t)| t).collect()
}

/// The superclasses of `cls` from the root, then `cls` itself.
fn lineage(reach: &Reach, cls: ClassId) -> Vec<ClassId> {
    let mut out: Vec<ClassId> = std::iter::successors(Some(cls), |&c| reach.classes.get(c).parent).collect();
    out.reverse();
    out
}

/// A table of the metadata addresses of `classes`.
fn rtti_list(module: &mut ObjectModule, reach: &Reach, decls: &mut Decls, classes: &[ClassId]) -> R<Blob> {
    let mut list = Blob::zeroed(8 * classes.len().max(1));
    for (i, &t) in classes.iter().enumerate() {
        list.data.push((8 * i, decls.rtti(module, reach, t)?));
    }
    Ok(list)
}

/// Defines the metadata of class or trait `cls`.
pub fn define(
    module: &mut ObjectModule,
    reach: &mut Reach,
    decls: &mut Decls,
    program: &Program,
    cls: ClassId,
) -> R<()> {
    let Program { ids, meta, slot_methods } = program;
    let l = decls.rtti;
    let (interfaces, count, name_at) = (l.interfaces, l.interfaces_count, l.name as usize);
    let c = reach.classes.get(cls);
    let is_trait = c.kind == Kind::Trait;
    let size = if is_trait { l.vtable } else { l.vtable + 8 * c.slots.len() as i32 };
    let mut blob = Blob { bytes: vec![0; size as usize], ..Blob::default() };
    blob.data.push((0, decls.rtti(module, reach, *meta)?));
    let mangled = reach.world.pool.mangle(c.name);
    let flags = match is_trait {
        true => vm::trait_flags(&mangled),
        false => {
            let names: Vec<&str> = lineage(reach, cls)
                .into_iter()
                .map(|a| reach.world.pool.top_name(reach.classes.get(a).name))
                .collect();
            vm::class_flags(&mangled, &names)
        }
    };
    blob.i32_at(l.flags, flags);
    blob.i32_at(l.id, ids[cls as usize].0);
    blob.i32_at(l.range, ids[cls as usize].1);
    let name: Vec<u16> = vm::java_name(reach.world.pool.top_name(c.name)).encode_utf16().collect();
    blob.data.push((name_at, decls.string(module, reach, &name)?));
    let traits = all_traits(reach, cls);
    blob.i32_at(count, traits.len() as i32);
    let list = rtti_list(module, reach, decls, &traits)?;
    blob.data.push((interfaces as usize, side_table(module, reach, cls, "interfaces", list)?));
    if !is_trait {
        class_part(module, reach, decls, cls, &traits, &mut blob)?;
        dispatch::define(module, reach, decls, cls, slot_methods, &mut blob)?;
    }
    let data = decls.rtti(module, reach, cls)?;
    blob.define(module, data)
}

/// Size, superclasses, reference map and itable of class `cls`, which implements `traits`.
fn class_part(
    module: &mut ObjectModule,
    reach: &mut Reach,
    decls: &mut Decls,
    cls: ClassId,
    traits: &[ClassId],
    blob: &mut Blob,
) -> R<()> {
    let l = decls.rtti;
    let (size, refs, at) = (l.size, l.ref_offsets, l.lineage as usize);
    blob.i32_at(size, reach.classes.get(cls).size as i32);
    let lineage = lineage(reach, cls);
    blob.i32_at(l.superclass_count, lineage.len() as i32 - 1);
    let map = reference_map_or_component(module, reach, decls, cls)?;
    if let Some(map) = map {
        blob.data.push((refs as usize, map));
    }
    let keys: Vec<i32> = (traits.iter())
        .map(|&t| vm::trait_key(&reach.world.pool.mangle(reach.classes.get(t).name)))
        .collect();
    let placed = vm::placement(&keys);
    let mut table = Blob::zeroed(16 * placed.slots.len());
    for (i, slot) in placed.slots.iter().enumerate() {
        if let Some(t) = slot {
            table.data.push((16 * i, decls.rtti(module, reach, traits[*t])?));
        }
    }
    blob.i32_at(l.itables_mask, placed.mask);
    blob.i32_at(l.itables_shift, placed.shift);
    blob.data.push((l.itables as usize, side_table(module, reach, cls, "itables", table)?));
    let size = vm::LINEAGE_SIZE;
    let chunks: Vec<&[ClassId]> = lineage.chunks(size).collect();
    let mut next = None;
    for (n, chunk) in chunks.iter().enumerate().rev() {
        let (mut table, base) = match n {
            0 => (std::mem::take(blob), at),
            _ => (Blob::zeroed(8 * (size + 1)), 0),
        };
        for (i, &c) in chunk.iter().enumerate() {
            table.data.push((base + 8 * i, decls.rtti(module, reach, c)?));
        }
        table.data.extend(next.map(|d| (base + 8 * size, d)));
        match n {
            0 => *blob = table,
            _ => next = Some(side_table(module, reach, cls, &format!("lineage{n}"), table)?),
        }
    }
    Ok(())
}

/// The reference map of `cls`'s instances: reference field offsets but the referent of a
/// `java.lang.ref.Reference`, -1, raw pointer field offsets (as of `unsafe.Ptr` and `CStruct2`),
/// -1; for an array class the metadata of its element class; for `runtime.Array` none.
fn reference_map_or_component(
    module: &mut ObjectModule,
    reach: &mut Reach,
    decls: &mut Decls,
    cls: ClassId,
) -> R<Option<DataId>> {
    let name = reach.world.pool.top_name(reach.classes.get(cls).name).to_owned();
    if name == "scala.scalanative.runtime.Array" {
        return Ok(None);
    }
    if let Some(elem) = vm::component_class(&name) {
        let g = reach.world.top(&elem);
        let elem = reach.classes.find(g).ok_or_else(|| format!("{elem} is not linked"))?;
        return decls.rtti(module, reach, elem).map(Some);
    }
    let referent = referent(reach.world);
    let pool = &reach.world.pool;
    let (mut strong, mut raw) = (Vec::new(), Vec::new());
    for (&f, field) in &reach.classes.get(cls).fields {
        match pool.ty(field.ty) {
            _ if f == referent && field.offset != reach.classes.header.object() => {
                return Err(format!("the referent of {name} does not follow the header"));
            }
            _ if f == referent => {}
            Type::Ref { .. } | Type::Array { .. } | Type::Null | Type::Unit => {
                strong.push(field.offset as i32)
            }
            Type::Ptr => raw.push(field.offset as i32),
            _ => {}
        }
    }
    strong.sort_unstable();
    raw.sort_unstable();
    let offsets: Vec<i32> = strong.into_iter().chain([-1]).chain(raw).chain([-1]).collect();
    let offsets = Blob { bytes: offsets.iter().flat_map(|o| o.to_le_bytes()).collect(), ..Blob::default() };
    side_table(module, reach, cls, "refs", offsets).map(Some)
}
