//! Aggregate values, of `@struct` classes and overflow pairs, as one Cranelift value per field.

use super::Decls;
use super::body::FnBuilder;
use crate::R;
use cranelift_codegen::ir::{AbiParam, InstBuilder, MemFlagsData, Value, types};
use nir::{Op, Param, Pool, Type, TypeId, Val, ValId};
use vm::struct_layout;

impl Decls {
    /// Determines the parameters or results that pass a value of NIR type `t`: one per field of a
    /// struct value. Refuses a struct value with an aggregate field.
    pub fn abi_params(&self, pool: &Pool, t: TypeId) -> R<Vec<AbiParam>> {
        match pool.ty(t) {
            Type::StructValue(fields) => fields.iter().map(|&f| self.abi_param(pool, f)).collect(),
            _ => Ok(vec![self.abi_param(pool, t)?]),
        }
    }

    /// Refuses a C function of NIR type `ty` that takes or returns a `@struct` value whose fields
    /// do not pass as the C ABI passes the struct (AAPCS64, System V x86-64): those of one field
    /// and those of two 8-byte integers or pointers, or two doubles, pass.
    pub fn check_c_struct_values(&self, pool: &Pool, ty: TypeId) -> R<()> {
        let Type::Function(params, ret) = pool.ty(ty) else { return Ok(()) };
        for &t in params.iter().chain([ret]) {
            let Type::StructValue(fields) = pool.ty(t) else { continue };
            let kinds = fields.iter().map(|&f| self.value_type(pool, f)).collect::<R<Vec<_>>>()?;
            let passes = match kinds.as_slice() {
                [_] => true,
                [a, b] => a == b && matches!(*a, types::I64 | types::F64),
                _ => false,
            };
            if !passes {
                let kinds: Vec<String> = kinds.iter().map(ToString::to_string).collect();
                return Err(format!(
                    "a @struct value of fields ({}) passed to or from C is not supported: its fields \
                     do not pass as the C ABI passes the struct",
                    kinds.join(", ")
                ));
            }
        }
        Ok(())
    }
}

impl FnBuilder<'_, '_> {
    /// Whether values of NIR type `t` are aggregates.
    pub fn is_aggregate(&self, t: TypeId) -> bool {
        matches!(self.reach.world.pool.ty(t), Type::StructValue(_))
    }

    /// Whether `v` is an aggregate: a local holding one or a zero value of a struct type.
    pub fn holds_aggregate(&self, v: ValId) -> bool {
        match *self.reach.world.pool.val(v) {
            Val::Local(l, _) => self.pairs.contains_key(&l.0),
            Val::Zero(t) => self.is_aggregate(t),
            Val::StructValue(_) => true,
            _ => false,
        }
    }

    /// The values passing `v` where a value of NIR type `ty` is expected: the fields of an
    /// aggregate, else `v` as `arg_of` gives it.
    pub fn flat_arg(&mut self, v: ValId, ty: TypeId) -> R<Vec<Value>> {
        match self.is_aggregate(ty) {
            true => self.parts(v),
            false => Ok(vec![self.arg_of(v, ty)?]),
        }
    }

    /// The fields of aggregate `v`, a local, a zero value or a constant.
    pub fn parts(&mut self, v: ValId) -> R<Vec<Value>> {
        match self.reach.world.pool.val(v).clone() {
            Val::Local(l, _) => {
                self.pairs.get(&l.0).cloned().ok_or_else(|| format!("undefined aggregate %{}", l.0))
            }
            Val::Zero(ty) => {
                let Type::StructValue(fields) = self.reach.world.pool.ty(ty).clone() else {
                    return Err("a zero aggregate of another type".into());
                };
                fields.into_iter().map(|f| self.zero(f)).collect()
            }
            Val::StructValue(vs) => vs.into_iter().map(|v| self.val(v)).collect(),
            v => Err(format!("aggregate value {v:?}")),
        }
    }

    /// Zero of NIR type `t`.
    fn zero(&mut self, t: TypeId) -> R<Value> {
        Ok(match self.ty(t)? {
            types::F32 => self.b.ins().f32const(0.0),
            types::F64 => self.b.ins().f64const(0.0),
            t => self.b.ins().iconst(t, 0),
        })
    }

    /// `insert aggr, value, index` into the fields of local `id`.
    pub fn insert(&mut self, id: u64, aggr: ValId, value: ValId, indexes: &[i32]) -> R<()> {
        let mut parts = self.parts(aggr)?;
        let [i] = indexes else { return Err("a nested insert".into()) };
        let t = parts.get(*i as usize).map(|&p| self.b.func.dfg.value_type(p)).ok_or("insert index")?;
        parts[*i as usize] = self.arg(value, t)?;
        self.pairs.insert(id, parts);
        Ok(())
    }

    /// `extract aggr, indexes` of an aggregate local.
    pub fn extract(&mut self, aggr: ValId, indexes: &[i32]) -> R<Value> {
        let parts = self.parts(aggr)?;
        let [i] = indexes else { return Err("a nested extract".into()) };
        parts.get(*i as usize).copied().ok_or_else(|| format!("extract index {i}"))
    }

    /// Translates `op`, of local `id`, if it loads or stores an aggregate, plainly or in a `var`;
    /// whether it did.
    pub fn aggregate_memory_op(&mut self, id: u64, op: &Op) -> R<bool> {
        let var_type = |b: &Self, slot: ValId| match *b.reach.world.pool.val(slot) {
            Val::Local(l, _) => b.var_types.get(&l.0).copied(),
            _ => None,
        };
        let (ty, ptr, stored) = match *op {
            Op::Load { ty, ptr, order: None } => (Some(ty), ptr, None),
            Op::Store { ty, ptr, value, order: None } => (Some(ty), ptr, Some(value)),
            Op::Varload(slot) => (var_type(self, slot), slot, None),
            Op::Varstore { slot, value } => (var_type(self, slot), slot, Some(value)),
            _ => return Ok(false),
        };
        let Some(ty) = ty.filter(|&t| self.is_aggregate(t)) else { return Ok(false) };
        let p = self.val(ptr)?;
        match stored {
            Some(value) => self.store_aggregate(value, ty, p)?,
            None => self.load_aggregate(id, ty, p)?,
        }
        Ok(true)
    }

    /// Loads the aggregate of NIR type `ty` at `ptr` into the fields of local `id`.
    fn load_aggregate(&mut self, id: u64, ty: TypeId, ptr: Value) -> R<()> {
        let Type::StructValue(fields) = self.reach.world.pool.ty(ty).clone() else {
            return Err("a load of another aggregate".into());
        };
        let offsets = struct_layout(&self.reach.world.pool, &fields).1;
        let mut parts = Vec::with_capacity(fields.len());
        for (f, off) in fields.into_iter().zip(offsets) {
            let t = self.ty(f)?;
            parts.push(self.b.ins().load(t, MemFlagsData::new(), ptr, off as i32));
        }
        self.pairs.insert(id, parts);
        Ok(())
    }

    /// Stores aggregate `v` of NIR type `ty` at `ptr`.
    fn store_aggregate(&mut self, v: ValId, ty: TypeId, ptr: Value) -> R<()> {
        let Type::StructValue(fields) = self.reach.world.pool.ty(ty).clone() else {
            return Err("a store of another aggregate".into());
        };
        let offsets = struct_layout(&self.reach.world.pool, &fields).1;
        for (part, off) in self.parts(v)?.into_iter().zip(offsets) {
            self.b.ins().store(MemFlagsData::new(), part, ptr, off as i32);
        }
        Ok(())
    }

    /// Binds `params` to `values`, the fields of an aggregate parameter to as many values.
    pub fn bind_params(&mut self, params: &[Param], values: &[Value]) {
        let mut rest = values;
        for p in params {
            let n = match self.reach.world.pool.ty(p.ty) {
                Type::StructValue(fields) => fields.len(),
                _ => 1,
            };
            let (now, later) = rest.split_at(n.min(rest.len()));
            if self.is_aggregate(p.ty) {
                self.pairs.insert(p.id.0, now.to_vec());
            } else if let Some(&v) = now.first() {
                self.vals.insert(p.id.0, v);
            }
            rest = later;
        }
    }
}
