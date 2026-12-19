//! Type tests: `is` by class id range or the bits of a trait, and the checked `as`.

use super::body::FnBuilder;
use super::flow::Fact;
use crate::R;
use crate::classes::{ClassId, Kind};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{InstBuilder, Value, types};
use cranelift_module::Module;
use nir::{Inst, Op, TypeId, Val, ValId};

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
    pub fn is_instance(&mut self, obj: ValId, ty: TypeId) -> R<Value> {
        let cls = self.tested_class(ty)?;
        let nullable = self.may_be_null(obj);
        let obj = self.arg_of(obj, ty)?;
        if !nullable {
            let rtti = self.load(self.decls.ptr, obj, 0);
            return self.has_class(rtti, cls);
        }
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

    fn tested_class(&mut self, ty: TypeId) -> R<ClassId> {
        Ok(self.reach.class_of_type(ty)?.ok_or("a type test against a non-class type")?)
    }

    /// Translates a type test and the conditional after it, `if (x.isInstanceOf[T]) … else …` or a
    /// typed pattern, in a release build as jumps alone if nothing else reads the test's result;
    /// returns whether it did.
    pub fn test_and_branch(&mut self, test: &Inst, next: Option<&Inst>) -> R<bool> {
        let (Inst::Let { id, op: op @ Op::Is { ty, obj }, .. }, Some(Inst::If(c, then, els))) = (test, next)
        else {
            return Ok(false);
        };
        let Some(flow) = &self.flow else { return Ok(false) };
        let own = matches!(self.reach.world.pool.val(*c), Val::Local(l, _) if l == id);
        let once = self.reads.get(&id.0) == Some(&1);
        if !own || !once || then.label() == els.label() || flow.arms.meeting(then, els).is_some() {
            return Ok(false);
        }

        let cls = self.tested_class(*ty)?;
        let nullable = self.may_be_null(*obj);
        let object = self.arg_of(*obj, *ty)?;
        self.learn(id.0, op)?;
        self.flow.iter_mut().for_each(|flow| flow.branch(id.0, then, els));
        let (then, then_args) = self.target(then)?;
        let (els, els_args) = self.target(els)?;

        if nullable {
            let present = self.b.create_block();
            self.b.ins().brif(object, present, &[], els, &els_args);
            self.b.switch_to_block(present);
        }
        let rtti = self.load(self.decls.ptr, object, 0);
        let ok = self.has_class(rtti, cls)?;
        self.b.ins().brif(ok, then, &then_args, els, &els_args);
        Ok(true)
    }

    /// Whether the class with metadata `rtti` is or extends `cls`: a comparison with the only class
    /// with instances that does, if the whole program is known and has one, a class id range test,
    /// or a look at the trait's bit table.
    fn has_class(&mut self, rtti: Value, cls: ClassId) -> R<Value> {
        let name = self.reach.classes.get(cls).name;
        if let Some(&only) = self.decls.facts.only_instances.get(&name) {
            let only = self.reach.link(only)?;
            let only = self.rtti_addr(only)?;
            return Ok(self.b.ins().icmp(IntCC::Equal, rtti, only));
        }
        let (id, range) = (self.decls.rtti.id, self.decls.rtti.range);
        Ok(if self.reach.classes.get(cls).kind == Kind::Trait {
            let own = self.load(types::I32, rtti, id);
            self.has_trait(own, cls)?
        } else {
            let own = self.load(types::I32, rtti, id);
            let target = self.rtti_addr(cls)?;
            let lo = self.load(types::I32, target, id);
            let hi = self.load(types::I32, target, range);
            let offset = self.b.ins().isub(own, lo);
            let width = self.b.ins().isub(hi, lo);
            self.b.ins().icmp(IntCC::UnsignedLessThanOrEqual, offset, width)
        })
    }

    /// Whether the class with id `class` extends `of`: its bit in the table of the trait.
    fn has_trait(&mut self, class: Value, of: ClassId) -> R<Value> {
        let ptr = self.decls.ptr;
        let bits = self.decls.trait_bits(self.module, self.reach, of)?;
        let bits = self.module.declare_data_in_func(bits, self.b.func);
        let bits = self.b.ins().symbol_value(ptr, bits);
        let at = self.b.ins().ushr_imm_u(class, 3);
        let at = self.b.ins().uextend(ptr, at);
        let at = self.b.ins().iadd(bits, at);
        let byte = self.load(types::I8, at, 0);
        let in_byte = self.b.ins().band_imm_u(class, 7);
        let bit = self.b.ins().ushr(byte, in_byte);
        Ok(self.b.ins().band_imm_u(bit, 1))
    }
}
