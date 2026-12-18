//! Type tests: `is` by class id range or trait search, and the checked `as`.

use super::body::FnBuilder;
use super::flow::Fact;
use crate::R;
use crate::classes::{ClassId, Kind};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{InstBuilder, Value, types};
use cranelift_module::Module;
use nir::{TypeId, Val, ValId};

impl FnBuilder<'_, '_> {
    /// `obj as ty`: `obj` if it is null or an instance of `ty`, else a thrown ClassCastException;
    /// unchecked when the static class of `obj` is a subclass of `ty`; `unit` as the `BoxedUnit`
    /// instance.
    pub fn cast(&mut self, obj: ValId, ty: TypeId) -> R<Value> {
        let o = self.arg_of(obj, ty)?;
        let Some(cls) = self.reach.class_of_type(ty)? else { return Ok(o) };
        let from = self.class_of_val(obj).ok().flatten();
        if from.is_some_and(|f| self.reach.classes.get(f).ancestors.contains(&cls)) {
            return Ok(o);
        }
        if self.fits(obj, cls) {
            return Ok(o);
        }
        let done = self.b.create_block();
        if self.may_be_null(obj) {
            let test = self.b.create_block();
            self.b.ins().brif(o, test, &[], done, &[]);
            self.b.switch_to_block(test);
        }
        let from = self.load(self.decls.ptr, o, 0);
        let ok = self.has_class(from, cls)?;
        let target = self.rtti_addr(cls)?;
        self.check(ok, super::checks::CLASS_CAST, &[from, target])?;
        self.b.ins().jump(done, &[]);
        self.b.switch_to_block(done);
        Ok(o)
    }

    /// Whether `obj` is known to be null or an instance of `cls` from a test before.
    fn fits(&self, obj: ValId, cls: ClassId) -> bool {
        match (&self.flow, self.reach.world.pool.val(obj)) {
            (Some(flow), Val::Local(l, _)) => flow.knows(Fact::Fits(l.0, cls)),
            _ => false,
        }
    }

    /// Whether `obj` is not null and an instance of type `ty`.
    pub fn is_instance(&mut self, obj: Value, ty: TypeId) -> R<Value> {
        let cls = self.reach.class_of_type(ty)?.ok_or("a type test against a non-class type")?;
        let test = self.b.create_block();
        let done = self.b.create_block();
        self.b.append_block_param(done, types::I8);
        let no = self.b.ins().iconst(types::I8, 0);
        self.b.ins().brif(obj, test, &[], done, &[no.into()]);
        self.b.switch_to_block(test);
        let rtti = self.load(self.decls.ptr, obj, 0);
        let result = self.has_class(rtti, cls)?;
        self.b.ins().jump(done, &[result.into()]);
        self.b.switch_to_block(done);
        Ok(self.b.block_params(done)[0])
    }

    /// Whether the class with metadata `rtti` is or extends `cls`: a comparison with the only class
    /// with instances that does, if the whole program is known and has one, a class id range test,
    /// or a search of the object's traits.
    fn has_class(&mut self, rtti: Value, cls: ClassId) -> R<Value> {
        let ptr = self.decls.ptr;
        let name = self.reach.classes.get(cls).name;
        if let Some(&only) = self.decls.facts.only_instances.get(&name) {
            let only = self.reach.link(only)?;
            let only = self.rtti_addr(only)?;
            return Ok(self.b.ins().icmp(IntCC::Equal, rtti, only));
        }
        let target = self.rtti_addr(cls)?;
        let l = &self.decls.rtti;
        let (id, range, traits, count) = (l.id, l.range, l.interfaces, l.interfaces_count);
        Ok(if self.reach.classes.get(cls).kind == Kind::Trait {
            let list = self.load(ptr, rtti, traits);
            let n = self.load(types::I32, rtti, count);
            let params = [ptr, types::I32, ptr];
            let has = self.decls.import(self.module, "scivolo_aot_has_trait", &params, Some(types::I8))?;
            let fref = self.module.declare_func_in_func(has, self.b.func);
            let call = self.b.ins().call(fref, &[list, n, target]);
            self.b.inst_results(call)[0]
        } else {
            let own = self.load(types::I32, rtti, id);
            let lo = self.load(types::I32, target, id);
            let hi = self.load(types::I32, target, range);
            let offset = self.b.ins().isub(own, lo);
            let width = self.b.ins().isub(hi, lo);
            self.b.ins().icmp(IntCC::UnsignedLessThanOrEqual, offset, width)
        })
    }
}
