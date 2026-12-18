//! Method lookup: the address of the method a receiver has for a signature.

use super::body::FnBuilder;
use crate::R;
use crate::classes::{Kind, is_virtual};
use cranelift_codegen::ir::{InstBuilder, Value};
use cranelift_module::Module;
use nir::{StrId, ValId};

const OBJECT: &str = "java.lang.Object";

impl FnBuilder<'_, '_> {
    /// Throws NullPointerException if `obj`, the receiver of a method whose address nobody reads,
    /// is null and no module.
    pub fn receiver_check(&mut self, obj: ValId) -> R<()> {
        let module = self.class_of_val(obj)?.is_some_and(|c| self.reach.classes.get(c).kind == Kind::Module);
        if module {
            return Ok(());
        }
        let o = self.arg(obj, self.decls.ptr)?;
        self.null_check_of(obj, o)
    }

    /// The address of method `sig` of `obj`: resolved here for modules and non-virtual methods,
    /// else from the vtable of its class, which starts with `Object`'s methods, or, if its static
    /// class has no slot, from the interface slots in a release build and else the itable; a method
    /// of `null` throws NullPointerException.
    pub fn method(&mut self, id: u64, obj: ValId, sig: StrId) -> R<Value> {
        let ptr = self.decls.ptr;
        let Some(cls) = self.class_of_val(obj)? else {
            return self.method_of_null(obj);
        };
        let kind = self.reach.classes.get(cls).kind;
        if kind == Kind::Module || !is_virtual(self.reach.world.pool.str(sig)) {
            let target = self.reach.classes.resolve(self.reach.world, cls, sig);
            let g = target?.ok_or_else(|| format!("no method {}", self.reach.world.pool.str(sig)))?;
            if super::linktime::is_linktime(self.reach.world, g) {
                self.linktime_methods.insert(id, g);
            }
            if kind != Kind::Module {
                let o = self.val(obj)?;
                self.null_check_of(obj, o)?;
            }
            let f = self.decls.func(self.module, self.reach, g)?;
            self.methods.insert(id, f);
            let fref = self.module.declare_func_in_func(f, self.b.func);
            return Ok(self.b.ins().func_addr(ptr, fref));
        }

        let o = self.val(obj)?;
        self.null_check_of(obj, o)?;
        let rtti = self.load(ptr, o, 0);
        let with_vtable = if kind == Kind::Trait { self.reach.link_top(OBJECT)? } else { cls };
        if let Some(&slot) = self.reach.classes.get(with_vtable).slot_of.get(&sig) {
            self.reach.vcalls.insert(sig);
            return Ok(self.load(ptr, rtti, self.decls.rtti.vtable + 8 * slot as i32));
        }
        if let Some(slot) = self.decls.facts.interface_slots.slot(&self.reach.classes, cls, sig) {
            self.reach.slot_calls.entry(sig).or_default().insert(cls);
            let table = self.load(ptr, rtti, self.decls.rtti.interface_slots);
            return Ok(self.load(ptr, table, 8 * slot as i32));
        }
        self.reach.icalls.entry(sig).or_default().insert(cls);
        // Temporary until #115 (AbstractMethodError): an itable miss stops the program.
        self.itable_lookup("scivolo_aot_itable", rtti, sig)
    }

    /// Throws NullPointerException for a method of `obj`, whose static type has no instances.
    fn method_of_null(&mut self, obj: ValId) -> R<Value> {
        let ty = self.type_of(obj)?;
        let pool = &self.reach.world.pool;
        let null = matches!(pool.val(obj), nir::Val::Null)
            || matches!(pool.ty(ty), nir::Type::Null | nir::Type::Nothing);
        if !null {
            return Err("a method of a value that is no object".into());
        }
        let null = self.b.ins().iconst(self.decls.ptr, 0);
        self.null_check(null)?;
        Ok(null)
    }
}
