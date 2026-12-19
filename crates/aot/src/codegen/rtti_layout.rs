//! Where the parts of a class's metadata are: a `java.lang.Class` instance with the first chunk
//! of its lineage, then the class id range, itable and vtable type tests and calls read.

use crate::R;
use crate::classes::Classes;
use crate::reach::Reach;

#[derive(Clone, Copy)]
pub struct RttiLayout {
    pub flags: i32,
    pub size: i32,
    pub name: i32,
    pub interfaces: i32,
    pub interfaces_count: i32,
    pub superclass_count: i32,
    pub ref_offsets: i32,
    pub itables_mask: i32,
    pub itables_shift: i32,
    pub itables: i32,
    pub lineage: i32,
    /// The class's id in hierarchy preorder and the last id of its subclasses.
    pub id: i32,
    pub range: i32,
    /// The table of interface methods by key, and its length.
    pub itable: i32,
    pub itable_len: i32,
    /// The table of interface methods by slot.
    pub interface_slots: i32,
    pub vtable: i32,
}

pub const CLASS: &str = "java.lang.Class";

impl RttiLayout {
    pub fn new(reach: &mut Reach) -> R<Self> {
        let meta = reach.link_top(CLASS)?;
        let classes: &Classes = &reach.classes;
        let mut field = |sig: &str| {
            let g = reach.world.member(classes.get(meta).name, sig);
            let f = classes.get(meta).fields.get(&g).ok_or_else(|| format!("no field {CLASS}::{sig}"))?;
            Ok::<_, String>(f.offset as i32)
        };
        for (sig, offset) in vm::GC_RTTI_FIELDS {
            if field(sig)? != (classes.header.object() + offset) as i32 {
                return Err(format!("{CLASS}::{sig} is not where Immix reads it"));
            }
        }
        let size = classes.get(meta).size as i32;
        let lineage = field("F7lineageO")?;
        if lineage + 8 != size {
            return Err(format!("{CLASS}::lineage is not its last field"));
        }
        let header = (size as usize + 8 * vm::LINEAGE_SIZE).next_multiple_of(8) as i32;
        Ok(RttiLayout {
            flags: field("F5flagsO")?,
            size: field("F4sizeO")?,
            name: field("F4nameO")?,
            interfaces: field("F10interfacesO")?,
            interfaces_count: field("F15interfacesCountO")?,
            superclass_count: field("F15superclassCountO")?,
            ref_offsets: field("F15refFieldOffsetsO")?,
            itables_mask: field("F11itablesMaskO")?,
            itables_shift: field("F12itablesShiftO")?,
            itables: field("F7itablesO")?,
            lineage,
            id: header,
            range: header + 4,
            itable: header + 8,
            itable_len: header + 16,
            interface_slots: header + 24,
            vtable: header + 32,
        })
    }
}
