// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   tools/src/main/scala/scala/scalanative/codegen/Lower.scala
//   tools/src/main/scala/scala/scalanative/codegen/llvm/AbstractCodeGen.scala
//! The memory order of field and pointer accesses with multithreading, as Scala Native's
//! `Lower` and its LLVM backend set it: atomic for `@volatile` fields and ordered accesses,
//! fences for final fields published safely (`@safePublish`).

use super::body::FnBuilder;
use crate::R;
use crate::classes::Classes;
use cranelift_codegen::ir::{AtomicRmwOp, InstBuilder, MemFlagsData, Value, types};
use cranelift_frontend::FunctionBuilder;
use cranelift_module::Module;
use nir::{Attr, GlobalId, MemoryOrder, TypeId, ValId};
use target_lexicon::Architecture;
use vm::World;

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
pub fn publishes(world: &mut World, classes: &Classes, g: GlobalId) -> bool {
    if !world.pool.member_sig(g).is_some_and(|s| s.starts_with('R')) {
        return false;
    }
    let Some(cls) = classes.find(world.owner(g)) else { return false };
    let fields: Vec<GlobalId> = classes.get(cls).fields.keys().copied().collect();
    fields.into_iter().any(|f| world.defn(f).is_ok_and(|d| safely_published(&d.attrs)))
}

/// Emits a fence of `order` for `arch`: on x86-64, which only lets a load pass an earlier store, an
/// instruction if it is sequentially consistent, else a barrier for the compiler alone.
fn emit_fence(b: &mut FunctionBuilder, arch: Architecture, order: MemoryOrder) {
    match arch == Architecture::X86_64 && order != MemoryOrder::SeqCst {
        true => b.ins().sequence_point(),
        false => b.ins().fence(),
    };
}

impl FnBuilder<'_, '_> {
    /// Emits a fence of `order`.
    pub fn fence(&mut self, order: MemoryOrder) {
        let arch = self.module.isa().triple().architecture;
        emit_fence(&mut self.b, arch, order);
    }

    /// Loads field `name` of type `ty` from `obj`, which is checked not to be null: after a
    /// fence if it is final and published safely, atomic if it is `@volatile`; both only with
    /// multithreading.
    pub fn field_load(&mut self, ty: TypeId, obj: ValId, name: GlobalId) -> R<Value> {
        let (o, offset) = self.field(obj, name)?;
        let t = self.ty(ty)?;
        let defn = self.reach.world.defn(name).ok();
        let attrs = defn.as_ref().map_or(&[][..], |d| &d.attrs[..]);
        if self.decls.concurrent && safely_published(attrs) {
            self.fence(MemoryOrder::Acquire);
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
    /// (multithreading).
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
    /// (multithreading).
    pub fn ordered_load(&mut self, t: types::Type, addr: Value, order: Option<MemoryOrder>) -> Value {
        match self.decls.concurrent && is_atomic(order) {
            true => self.atomic_load(t, addr),
            false => self.b.ins().load(t, MemFlagsData::new(), addr, 0),
        }
    }

    /// Stores `v` at `addr` with `order`: atomic if the order is stronger than `Unordered`
    /// (multithreading).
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
    /// On x86-64 an exchange, there one instruction instead of a store and a fence.
    fn atomic_store(&mut self, v: Value, addr: Value) {
        let flags = MemFlagsData::new();
        let t = self.b.func.dfg.value_type(v);
        let v = match t.is_float() {
            true => self.b.ins().bitcast(t.as_int(), flags, v),
            false => v,
        };
        match self.module.isa().triple().architecture {
            Architecture::X86_64 => {
                let t = self.b.func.dfg.value_type(v);
                self.b.ins().atomic_rmw(t, flags, AtomicRmwOp::Xchg, addr, v);
            }
            _ => {
                self.b.ins().atomic_store(flags, v, addr);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cranelift_codegen::ir::Function;
    use cranelift_frontend::FunctionBuilderContext;

    /// The instructions of a function with a fence of `order` for `arch`.
    fn fenced(arch: Architecture, order: MemoryOrder) -> String {
        let (mut func, mut ctx) = (Function::new(), FunctionBuilderContext::new());
        let mut b = FunctionBuilder::new(&mut func, &mut ctx);
        let block = b.create_block();
        b.switch_to_block(block);
        emit_fence(&mut b, arch, order);
        func.display().to_string()
    }

    #[test]
    fn only_sequentially_consistent_fences_are_instructions_on_x86_64() {
        let arm = Architecture::Aarch64(target_lexicon::Aarch64Architecture::Aarch64);
        for order in [MemoryOrder::Acquire, MemoryOrder::Release, MemoryOrder::AcqRel] {
            let x86 = fenced(Architecture::X86_64, order);
            assert!(x86.contains("sequence_point") && !x86.contains("fence"), "{x86}");
            assert!(fenced(arm, order).contains("fence"));
        }
        assert!(fenced(Architecture::X86_64, MemoryOrder::SeqCst).contains("fence"));
    }
}
