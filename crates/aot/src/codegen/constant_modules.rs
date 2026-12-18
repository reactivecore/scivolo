// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   tools/src/main/scala/scala/scalanative/codegen/Generate.scala
//   tools/src/main/scala/scala/scalanative/codegen/Lower.scala
//! Access to modules: the instance of a constant one is data of the executable, any other comes
//! from its load function.

use super::Decls;
use super::body::FnBuilder;
use crate::R;
use crate::blob::Blob;
use crate::classes::ClassId;
use crate::reach::Reach;
use cranelift_codegen::ir::{InstBuilder, Value};
use cranelift_module::{DataId, Linkage, Module};
use cranelift_object::ObjectModule;

impl Decls {
    /// The instance of module `cls` if it is constant, defined on first use; writable, as a lock
    /// word is.
    pub fn constant_module(
        &mut self,
        module: &mut ObjectModule,
        reach: &mut Reach,
        cls: ClassId,
    ) -> R<Option<DataId>> {
        let class = reach.classes.get(cls);
        let (name, size) = (class.name, class.size);
        if !self.facts.constant_modules.contains(&name) {
            return Ok(None);
        }
        if let Some(&id) = self.constant_modules.get(&cls) {
            return Ok(Some(id));
        }
        reach.allocate(cls);
        let symbol = format!("_S{}.instance", reach.world.pool.mangle(name));
        let id = module.declare_data(&symbol, Linkage::Local, true, false).map_err(|e| e.to_string())?;
        let mut instance = Blob::zeroed(size as usize);
        instance.data.push((0, self.rtti(module, reach, cls)?));
        instance.define(module, id)?;
        self.constant_modules.insert(cls, id);
        Ok(Some(id))
    }
}

impl FnBuilder<'_, '_> {
    /// The instance of module `cls`, constructed on first use unless it is constant.
    pub fn module_instance(&mut self, cls: ClassId) -> R<Value> {
        if let Some(instance) = self.decls.constant_module(self.module, self.reach, cls)? {
            let instance = self.module.declare_data_in_func(instance, self.b.func);
            return Ok(self.b.ins().symbol_value(self.decls.ptr, instance));
        }
        let load = self.decls.module_load(self.module, self.reach, cls)?;
        let load = self.module.declare_func_in_func(load, self.b.func);
        let call = self.b.ins().call(load, &[]);
        Ok(self.b.inst_results(call)[0])
    }
}
