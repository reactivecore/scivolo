//! A bit table for each trait the program tests for: bit `id` tells whether the class with that id
//! extends the trait.

use crate::R;
use crate::blob::Blob;
use crate::classes::{ClassId, Kind};
use crate::codegen::Decls;
use crate::reach::Reach;
use cranelift_module::{DataId, Linkage, Module};
use cranelift_object::ObjectModule;

impl Decls {
    /// The bit table of trait `cls`.
    pub fn trait_bits(&mut self, module: &mut ObjectModule, reach: &Reach, cls: ClassId) -> R<DataId> {
        if let Some(&id) = self.trait_bits.get(&cls) {
            return Ok(id);
        }
        let symbol = format!("_S{}.classes", reach.world.pool.mangle(reach.classes.get(cls).name));
        let id = module.declare_data(&symbol, Linkage::Local, false, false).map_err(|e| e.to_string())?;
        self.trait_bits.insert(cls, id);
        Ok(id)
    }
}

/// Defines the bit tables declared so far for classes with `ids`.
pub fn define(module: &mut ObjectModule, reach: &Reach, decls: &Decls, ids: &[(i32, i32)]) -> R<()> {
    let classes: Vec<_> =
        reach.classes.all.iter().zip(ids).filter(|(class, _)| class.kind != Kind::Trait).collect();
    for (tested, &table) in &decls.trait_bits {
        let mut bits = Blob::zeroed(classes.len() / 8 + 1);
        for (class, (id, _)) in &classes {
            if class.ancestors.contains(tested) {
                bits.bytes[*id as usize / 8] |= 1 << (id % 8);
            }
        }
        bits.define(module, table)?;
    }
    Ok(())
}
