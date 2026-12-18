//! The data by which `c/module_wait.c` tells virtual threads apart.

use super::Decls;
use crate::R;
use crate::reach::Reach;
use cranelift_module::{DataDescription, Linkage, Module};
use cranelift_object::ObjectModule;

/// The class of virtual threads.
const VIRTUAL_THREAD: &str = "java.lang.VirtualThread";
/// The data that holds the metadata of `VIRTUAL_THREAD`, or 0 in a program without virtual threads.
const VIRTUAL_THREAD_CLASS: &str = "scivolo_aot_virtual_thread_class";

/// Defines `VIRTUAL_THREAD_CLASS`, which holds the metadata of `VIRTUAL_THREAD` if the program
/// creates one, else 0.
pub fn define(module: &mut ObjectModule, reach: &mut Reach, decls: &mut Decls) -> R<()> {
    let name = reach.world.top(VIRTUAL_THREAD);
    let mut desc = DataDescription::new();
    desc.set_align(8);
    desc.define(Box::new([0; 8]));
    if let Some(cls) = reach.classes.find(name).filter(|&cls| reach.is_allocated(cls)) {
        let rtti = decls.rtti(module, reach, cls)?;
        let rtti = module.declare_data_in_data(rtti, &mut desc);
        desc.write_data_addr(0, rtti, 0);
    }
    let id =
        module.declare_data(VIRTUAL_THREAD_CLASS, Linkage::Export, true, false).map_err(|e| e.to_string())?;
    module.define_data(id, &desc).map_err(|e| e.to_string())
}
