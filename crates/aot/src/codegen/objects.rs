//! Operations on objects: modules, allocation, fields and type tests.

use super::body::FnBuilder;
use super::thread_state::{self, ALLOCATOR};
use crate::R;
use crate::classes::ClassId;
use cranelift_codegen::ir::{InstBuilder, MemFlagsData, Value, types};
use cranelift_module::{FuncId, Module};
use nir::{GlobalId, Op, ValId};

const BOXED_UNIT: &str = "scala.scalanative.runtime.BoxedUnit$";

impl FnBuilder<'_, '_> {
    pub fn object_op(&mut self, id: u64, op: &Op) -> R<Option<Value>> {
        if matches!(op, Op::Classalloc { .. } | Op::Arrayalloc { .. }) {
            self.non_null.insert(id);
        }
        Ok(Some(match op {
            Op::Module(g) => {
                let cls = self.reach.link(*g)?;
                self.module_instance(cls)?
            }
            Op::Classalloc { name, zone } => {
                if zone.is_some() {
                    // Temporary until #115 (zones).
                    return Err("allocation in a zone is not supported yet".into());
                }
                let cls = self.reach.link(*name)?;
                self.alloc(cls)?
            }
            Op::Fieldload { ty, .. } if matches!(self.reach.world.pool.ty(*ty), nir::Type::Unit) => {
                self.b.ins().iconst(types::I8, 0)
            }
            Op::Fieldload { ty, obj, name } => self.field_load(*ty, *obj, *name)?,
            Op::Fieldstore { ty, obj, name, value } => {
                let at = self.field(*obj, *name)?;
                let v = match self.reach.world.pool.ty(*ty) {
                    nir::Type::Unit => self.boxed_unit()?,
                    _ => self.arg_of(*value, *ty)?,
                };
                self.field_store(*name, at, v)?;
                return Ok(None);
            }
            Op::Field { obj, name } => {
                let (o, offset) = self.field(*obj, *name)?;
                self.b.ins().iadd_imm_s(o, offset as i64)
            }
            Op::Method { obj, .. } if !self.read.contains(&id) => {
                self.receiver_check(*obj)?;
                return Ok(None);
            }
            Op::Method { obj, sig } => self.method(id, *obj, *sig)?,
            Op::Is { ty, obj } => {
                let o = self.arg_of(*obj, *ty)?;
                self.is_instance(o, *ty)?
            }
            Op::Arrayalloc { zone: Some(_), .. } => {
                return Err("allocation in a zone is not supported yet".into());
            }
            Op::Arrayalloc { ty, init, .. } => self.array_alloc(*ty, *init)?,
            Op::Arrayload { ty, arr, idx } => {
                let t = self.ty(*ty)?;
                let at = self.element(*ty, *arr, *idx)?;
                self.load(t, at, 0)
            }
            Op::Arraystore { ty, arr, idx, value } => {
                let at = self.element(*ty, *arr, *idx)?;
                let v = self.arg_of(*value, *ty)?;
                self.b.ins().store(MemFlagsData::new(), v, at, 0);
                return Ok(None);
            }
            Op::Arraylength(arr) => self.array_length(*arr)?,
            Op::Box { ty, obj } => self.boxing(*ty, *obj, true)?,
            Op::Unbox { ty, obj } => self.boxing(*ty, *obj, false)?,
            Op::As { ty, obj } => self.cast(*obj, *ty)?,
            Op::Dynmethod { obj, sig } => self.dyn_method(*obj, *sig)?,
            // Temporary until #115 (aggregates).
            op => return Err(format!("operation not supported yet: {op:?}")),
        }))
    }

    /// A new instance of `cls` from the collector, with its header set; an exhausted heap throws
    /// OutOfMemoryError to the instruction's handler.
    pub fn alloc(&mut self, cls: ClassId) -> R<Value> {
        self.reach.allocate(cls);
        let rtti = self.rtti_addr(cls)?;
        let size = self.b.ins().iconst(self.decls.ptr, self.reach.classes.get(cls).size as i64);
        self.allocated("scivolo_gc_try_alloc", "scivolo_aot_new_slow", &[rtti, size])
    }

    /// The object C function `fast` makes of `args` with the thread's allocator, else `slow` of `args`,
    /// which may throw.
    pub fn allocated(&mut self, fast: &'static str, slow: &'static str, args: &[Value]) -> R<Value> {
        let ptr = self.decls.ptr;
        let types = vec![ptr; args.len() + 1];
        let fast = self.decls.import(self.module, fast, &types, Some(ptr))?;
        let slow = self.decls.import(self.module, slow, &types[1..], Some(ptr))?;
        let (full, done) = (self.b.create_block(), self.b.create_block());
        self.b.append_block_param(done, ptr);

        let allocator = thread_state::load(&mut self.b, ptr, ALLOCATOR);
        let object = self.called(fast, &[args, &[allocator]].concat());
        self.b.ins().brif(object, done, &[object.into()], full, &[]);

        self.b.set_cold_block(full);
        self.b.switch_to_block(full);
        let object = self.called(slow, args);
        let unwind = self.unwind.clone();
        self.after_call(&unwind)?;
        if let Some(after) = self.b.current_block() {
            self.b.set_cold_block(after);
        }
        self.b.ins().jump(done, &[object.into()]);
        self.b.switch_to_block(done);
        Ok(self.b.block_params(done)[0])
    }

    /// The result of a call of `f` with `args`.
    fn called(&mut self, f: FuncId, args: &[Value]) -> Value {
        let f = self.module.declare_func_in_func(f, self.b.func);
        let call = self.b.ins().call(f, args);
        self.b.inst_results(call)[0]
    }

    pub fn rtti_addr(&mut self, cls: ClassId) -> R<Value> {
        let data = self.decls.rtti(self.module, self.reach, cls)?;
        let gv = self.module.declare_data_in_func(data, self.b.func);
        Ok(self.b.ins().symbol_value(self.decls.ptr, gv))
    }

    /// The static class of value `v`, if it is an object.
    pub fn class_of_val(&mut self, v: ValId) -> R<Option<ClassId>> {
        Ok(Some(match self.reach.world.pool.val(v) {
            nir::Val::String(_) => self.reach.link_top("java.lang.String")?,
            nir::Val::ClassOf(_) => self.reach.link_top(crate::codegen::CLASS)?,
            nir::Val::Unit => self.reach.link_top(BOXED_UNIT)?,
            nir::Val::Null => return Ok(None),
            _ => {
                let ty = self.type_of(v)?;
                return self.reach.class_of_type(ty);
            }
        }))
    }

    /// The `BoxedUnit` instance, the value of `unit` where an object is expected.
    pub fn boxed_unit(&mut self) -> R<Value> {
        let cls = self.reach.link_top(BOXED_UNIT)?;
        self.module_instance(cls)
    }

    /// Object `obj`, checked not to be null, and the offset of its field `name`.
    pub fn field(&mut self, obj: ValId, name: GlobalId) -> R<(Value, i32)> {
        let o = self.val(obj)?;
        self.null_check_of(obj, o)?;
        Ok((o, self.field_offset(name)?))
    }

    fn field_offset(&mut self, name: GlobalId) -> R<i32> {
        let owner = self.reach.link(self.reach.world.owner(name))?;
        match self.reach.classes.get(owner).fields.get(&name) {
            Some(f) => Ok(f.offset as i32),
            None => Err(format!("no field {}", self.reach.world.name(name))),
        }
    }

    pub fn load(&mut self, t: types::Type, addr: Value, offset: i32) -> Value {
        self.b.ins().load(t, MemFlagsData::new(), addr, offset)
    }
}
