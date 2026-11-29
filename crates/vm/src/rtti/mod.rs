// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   tools/src/main/scala/scala/scalanative/codegen/RuntimeTypeInformation.scala
//   tools/src/main/scala/scala/scalanative/codegen/FieldLayout.scala
//! Runtime type information: every class's `java.lang.Class` object, laid out as Scala Native expects.

mod itable;
mod tables;

use crate::class::{ClassId, Kind};
use crate::heap;
use crate::{Vm, VmError};

pub use itable::{Placement, placement, trait_key};
pub use tables::{class_flags, component_class, java_name, trait_flags};

/// The primitive classes in id order, with the name `Class.getName` reports for each.
pub const PRIMITIVES: [(&str, &str); 11] = [
    ("PrimitiveByte", "byte"),
    ("PrimitiveShort", "short"),
    ("PrimitiveInt", "int"),
    ("PrimitiveLong", "long"),
    ("PrimitiveChar", "char"),
    ("PrimitiveFloat", "float"),
    ("PrimitiveDouble", "double"),
    ("PrimitiveBoolean", "boolean"),
    ("PrimitiveUnit", "void"),
    ("RawSize", "size"),
    ("RawPtr", "pointer"),
];

/// The `java.lang.Class` fields the collector reads, at their offsets in its C `Rtti` struct;
/// `lineage` is the last field, its first chunk follows it in place.
pub const GC_RTTI_FIELDS: [(&str, usize); 5] =
    [("F5flagsO", 8), ("F4nameO", 24), ("F4sizeO", 32), ("F15refFieldOffsetsO", 40), ("F7lineageO", 64)];

/// The superclasses a class's metadata holds in place; deeper ones follow a link
/// (`SCALANATIVE_RTTI_LINEAGE_SIZE`).
pub const LINEAGE_SIZE: usize = 8;

#[derive(Default)]
pub struct Rtti {
    pub meta: Option<ClassId>,
    pub meta_size: usize,
    pending: Vec<ClassId>,
    unnamed: Vec<ClassId>,
    pub strings_ready: bool,
    /// The itable of classes without traits: one empty slot.
    pub empty_itable: usize,
}

impl Rtti {
    /// Where a class's metadata keeps its `ClassId`: after the lineage chunk that ends it.
    fn id_offset(&self) -> usize {
        self.meta_size + 8 * LINEAGE_SIZE
    }
}

impl Vm {
    pub fn bootstrap(&mut self) -> Result<(), VmError> {
        let meta = self.link_top("java.lang.Class")?;
        self.rtti.meta = Some(meta);
        self.rtti.meta_size = self.class(meta).size as usize;
        for (sig, offset) in GC_RTTI_FIELDS {
            if self.meta_field(sig)? != offset {
                return Err(VmError::Unsupported(format!(
                    "java.lang.Class::{sig} is not where Immix reads it"
                )));
            }
        }
        if self.meta_field("F7lineageO")? + 8 != self.rtti.meta_size {
            return Err(VmError::Unsupported("java.lang.Class::lineage is not its last field".into()));
        }
        self.rtti.empty_itable = self.heap.permanent(16, heap::Blob::Words);
        for id in std::mem::take(&mut self.rtti.pending) {
            self.init_rtti(id)?;
        }
        self.link_rtti(meta)?;
        self.link_top("java.lang.String")?;
        self.link_top("scala.scalanative.runtime.CharArray")?;
        self.rtti.strings_ready = true;
        for id in std::mem::take(&mut self.rtti.unnamed) {
            self.name_rtti(id)?;
        }
        Ok(())
    }

    pub fn init_rtti(&mut self, id: ClassId) -> Result<(), VmError> {
        let Some(meta) = self.rtti.meta.or_else(|| (self.class_name(id) == "java.lang.Class").then_some(id))
        else {
            self.rtti.pending.push(id);
            return Ok(());
        };
        let meta_size = self.class(meta).size as usize;
        let id_offset = meta_size + 8 * LINEAGE_SIZE;
        let addr = self.heap.permanent(id_offset + 8, heap::Blob::Object);
        self.classes.all[id as usize].rtti = addr;
        heap::write(addr, self.class(meta).rtti);
        heap::write(addr + id_offset, id);
        if self.rtti.meta.is_some() {
            self.link_rtti(id)?;
        }
        match self.rtti.strings_ready {
            true => self.name_rtti(id),
            false => {
                self.rtti.unnamed.push(id);
                Ok(())
            }
        }
    }

    /// Fills the metadata of `id` as `RuntimeTypeInformation.value` does: its flags, all its
    /// traits by name, and for a class its size, superclasses, reference map and itable.
    fn link_rtti(&mut self, id: ClassId) -> Result<(), VmError> {
        let rtti = self.class(id).rtti;
        let flags = self.rtti_flags(id);
        heap::write(rtti + self.meta_field("F5flagsO")?, flags);

        let traits: Vec<usize> = self.all_traits(id).into_iter().map(|t| self.class(t).rtti).collect();
        let interfaces = self.heap.permanent(8 * traits.len(), heap::Blob::Words);
        for (i, t) in traits.iter().enumerate() {
            heap::write(interfaces + 8 * i, *t);
        }
        heap::write(rtti + self.meta_field("F15interfacesCountO")?, traits.len() as i32);
        heap::write(rtti + self.meta_field("F10interfacesO")?, interfaces);
        if self.class(id).kind == Kind::Trait {
            return Ok(());
        }

        heap::write(rtti + self.meta_field("F4sizeO")?, self.class(id).size as i32);
        let lineage = self.lineage(id);
        heap::write(rtti + self.meta_field("F15superclassCountO")?, lineage.len() as i32 - 1);
        let map = self.reference_map_or_component(id)?;
        heap::write(rtti + self.meta_field("F15refFieldOffsetsO")?, map);
        let itable = self.itable(id);
        heap::write(rtti + self.meta_field("F11itablesMaskO")?, itable.mask);
        heap::write(rtti + self.meta_field("F12itablesShiftO")?, itable.shift);
        heap::write(rtti + self.meta_field("F7itablesO")?, itable.slots);
        let entries: Vec<usize> = lineage.iter().map(|&c| self.class(c).rtti).collect();
        let at = rtti + self.meta_field("F7lineageO")?;
        self.write_lineage(at, &entries);
        Ok(())
    }

    /// Writes `entries` into the chunk at `at` and the chunks it links, `LINEAGE_SIZE` each.
    fn write_lineage(&mut self, at: usize, entries: &[usize]) {
        for (i, &e) in entries.iter().take(LINEAGE_SIZE).enumerate() {
            heap::write(at + 8 * i, e);
        }
        if entries.len() > LINEAGE_SIZE {
            let next = self.heap.permanent(8 * (LINEAGE_SIZE + 1), heap::Blob::Words);
            heap::write(at + 8 * LINEAGE_SIZE, next);
            self.write_lineage(next, &entries[LINEAGE_SIZE..]);
        }
    }

    fn meta_field(&mut self, sig: &str) -> Result<usize, VmError> {
        let g = self.world.top("java.lang.Class");
        let g = self.world.member(g, sig);
        self.field_offset(g)
    }

    fn name_rtti(&mut self, id: ClassId) -> Result<(), VmError> {
        let name = java_name(self.class_name(id)).to_owned();
        let s = self.new_string_in(&name, crate::object::Space::Permanent)?;
        let at = self.class(id).rtti + self.meta_field("F4nameO")?;
        heap::write(at, s);
        Ok(())
    }

    pub fn class_name(&self, id: ClassId) -> &str {
        self.world.pool.top_name(self.class(id).name)
    }

    /// The class of the object at `obj`, read from its header.
    pub fn class_of(&self, obj: usize) -> ClassId {
        self.class_of_rtti(heap::read(obj))
    }

    /// The class whose `java.lang.Class` object is at `rtti`.
    pub fn class_of_rtti(&self, rtti: usize) -> ClassId {
        heap::read(rtti + self.rtti.id_offset())
    }
}
