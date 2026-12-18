//! Loads of settled fields.

use super::super::closed_world::ClosedWorld;
use super::{SettledFields, object};
use crate::codegen::Graph;
use nir::{Body, GlobalId, Inst, Local, Op, Pool, Type, TypeId, Val, ValId};
use rustc_hash::{FxHashMap, FxHashSet};

/// A store of a field of an object the body creates.
struct Store {
    /// The index of the instruction and its block.
    at: usize,
    block: Local,
    value: ValId,
}

/// Replaces each load of a field of an object of `created` by a copy of the value stored, if the
/// field is settled and control has passed the store; returns whether there was one.
pub fn forward(
    pool: &Pool,
    closed: &ClosedWorld,
    (settled, created): (&SettledFields, &FxHashSet<u64>),
    graph: &Graph,
    body: &mut Body,
) -> bool {
    let mut stores: FxHashMap<(u64, GlobalId), Option<Store>> = FxHashMap::default();
    for_each_op(body, |at, block, op| {
        let Op::Fieldstore { obj, name, value, .. } = *op else { return };
        let Some(obj) = object(pool, created, obj).filter(|_| settled.has(name)) else { return };
        let store = Some(Store { at, block, value });
        stores.entry((obj, name)).and_modify(|store| *store = None).or_insert(store);
    });

    let mut loads = Vec::new();
    for_each_op(body, |at, block, op| {
        let Op::Fieldload { ty, obj, name } = *op else { return };
        let store = object(pool, created, obj).and_then(|obj| stores.get(&(obj, name))?.as_ref());
        let Some(store) = store else { return };
        let passed = if store.block == block { store.at < at } else { graph.passed(store.block, block) };
        if passed && stands_for(pool, closed, store.value, ty) {
            loads.push((at, store.value));
        }
    });
    for &(at, value) in &loads {
        if let Inst::Let { op, .. } = &mut body.insts[at] {
            *op = Op::Copy(value);
        }
    }
    !loads.is_empty()
}

/// Calls `f` with each operation, its index and the label of its block.
fn for_each_op(body: &Body, mut f: impl FnMut(usize, Local, &Op)) {
    let mut block = Local(0);
    for (at, inst) in body.insts.iter().enumerate() {
        match inst {
            Inst::Label(l, _) => block = *l,
            Inst::Let { op, .. } => f(at, block, op),
            _ => {}
        }
    }
}

/// Whether `v` may be read where a value of type `ty` was: a primitive of that type, or a local whose
/// static type is `ty` or a class that extends it.
fn stands_for(pool: &Pool, closed: &ClosedWorld, v: ValId, ty: TypeId) -> bool {
    match pool.val(v) {
        Val::Local(_, of) if *of == ty => !matches!(pool.ty(ty), Type::Unit),
        Val::Local(..) => closed.upcast(pool, v, ty),
        Val::True | Val::False => matches!(pool.ty(ty), Type::Bool),
        Val::Char(_) => matches!(pool.ty(ty), Type::Char),
        Val::Byte(_) => matches!(pool.ty(ty), Type::Byte),
        Val::Short(_) => matches!(pool.ty(ty), Type::Short),
        Val::Int(_) => matches!(pool.ty(ty), Type::Int),
        Val::Long(_) => matches!(pool.ty(ty), Type::Long),
        Val::Float(_) => matches!(pool.ty(ty), Type::Float),
        Val::Double(_) => matches!(pool.ty(ty), Type::Double),
        _ => false,
    }
}
