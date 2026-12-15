// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   tools/src/main/scala/scala/scalanative/codegen/Lower.scala
//   tools/src/main/scala/scala/scalanative/codegen/llvm/AbstractCodeGen.scala
//! The memory order of field and pointer accesses with `--multithreading`, as Scala Native's
//! `Lower` and its LLVM backend set it: atomic for `@volatile` fields and ordered accesses,
//! fences for final fields published safely (`@safePublish`).

use super::body::FnBuilder;
use crate::R;
use crate::reach::Reach;
use cranelift_codegen::ir::{InstBuilder, MemFlagsData, Value, types};
use nir::{Attr, GlobalId, MemoryOrder, TypeId, ValId};

/// Whether an access with `order` is atomic: one with any order but `Unordered`.
fn is_atomic(order: Option<MemoryOrder>) -> bool {
    order.is_some_and(|o| o != MemoryOrder::Unordered)
}

/// Whether field attributes `attrs` mark a final field published safely (`@safePublish`).
fn safely_published(attrs: &[Attr]) -> bool {
    attrs.iter().any(|a| matches!(a, Attr::Final)) && attrs.iter().any(|a| matches!(a, Attr::SafePublish))
}

/// Whether field attributes `attrs` mark a `@volatile` field.
fn volatile(attrs: &[Attr]) -> bool {
    attrs.iter().any(|a| matches!(a, Attr::Volatile))
}

/// Whether function `g` is a constructor of a class with a final field published safely, after
/// which Scala Native's `Lower` puts a release fence before each return.
pub fn publishes(reach: &mut Reach, g: GlobalId) -> bool {
    if !reach.world.pool.member_sig(g).is_some_and(|s| s.starts_with('R')) {
        return false;
    }
    let Some(cls) = reach.classes.find(reach.world.owner(g)) else { return false };
    let fields: Vec<GlobalId> = reach.classes.get(cls).fields.keys().copied().collect();
    fields.into_iter().any(|f| reach.world.defn(f).is_ok_and(|d| safely_published(&d.attrs)))
}

impl FnBuilder<'_, '_> {
    /// Loads field `name` of type `ty` from `obj`, which is checked not to be null: after a
    /// fence if it is final and published safely, atomic if it is `@volatile`; both only with
    /// `--multithreading`.
    pub fn field_load(&mut self, ty: TypeId, obj: ValId, name: GlobalId) -> R<Value> {
        let (o, offset) = self.field(obj, name)?;
        let t = self.ty(ty)?;
        let defn = self.reach.world.defn(name).ok();
        let attrs = defn.as_ref().map_or(&[][..], |d| &d.attrs[..]);
        if self.decls.concurrent && safely_published(attrs) {
            self.b.ins().fence();
        }
        Ok(match self.decls.concurrent && volatile(attrs) {
            true => {
                let addr = self.b.ins().iadd_imm_s(o, offset as i64);
                self.atomic_load(t, addr)
            }
            false => self.b.ins().load(t, MemFlagsData::new(), o, offset),
        })
    }

    /// Stores `v` into field `name` at `offset` of object `o`, atomic if the field is `@volatile`
    /// (`--multithreading`).
    pub fn field_store(&mut self, name: GlobalId, (o, offset): (Value, i32), v: Value) -> R<()> {
        let atomic = self.decls.concurrent && self.reach.world.defn(name).is_ok_and(|d| volatile(&d.attrs));
        match atomic {
            true => {
                let addr = self.b.ins().iadd_imm_s(o, offset as i64);
                self.atomic_store(v, addr);
            }
            false => {
                self.b.ins().store(MemFlagsData::new(), v, o, offset);
            }
        }
        Ok(())
    }

    /// Loads a `t` from `addr` with `order`: atomic if the order is stronger than `Unordered`
    /// (`--multithreading`).
    pub fn ordered_load(&mut self, t: types::Type, addr: Value, order: Option<MemoryOrder>) -> Value {
        match self.decls.concurrent && is_atomic(order) {
            true => self.atomic_load(t, addr),
            false => self.b.ins().load(t, MemFlagsData::new(), addr, 0),
        }
    }

    /// Stores `v` at `addr` with `order`: atomic if the order is stronger than `Unordered`
    /// (`--multithreading`).
    pub fn ordered_store(&mut self, v: Value, addr: Value, order: Option<MemoryOrder>) {
        match self.decls.concurrent && is_atomic(order) {
            true => self.atomic_store(v, addr),
            false => {
                self.b.ins().store(MemFlagsData::new(), v, addr, 0);
            }
        }
    }

    /// A sequentially consistent load of a `t` from `addr`; a float through the integer of its
    /// width.
    fn atomic_load(&mut self, t: types::Type, addr: Value) -> Value {
        let flags = MemFlagsData::new();
        match t.is_float() {
            true => {
                let bits = self.b.ins().atomic_load(t.as_int(), flags, addr);
                self.b.ins().bitcast(t, flags, bits)
            }
            false => self.b.ins().atomic_load(t, flags, addr),
        }
    }

    /// A sequentially consistent store of `v` at `addr`; a float through the integer of its width.
    fn atomic_store(&mut self, v: Value, addr: Value) {
        let flags = MemFlagsData::new();
        let t = self.b.func.dfg.value_type(v);
        let v = match t.is_float() {
            true => self.b.ins().bitcast(t.as_int(), flags, v),
            false => v,
        };
        self.b.ins().atomic_store(flags, v, addr);
    }
}
