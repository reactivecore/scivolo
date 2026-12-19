// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   tools/src/main/scala/scala/scalanative/linker/Infos.scala
//! What the code generator may rely on in a release build.

use super::interface_slots::InterfaceSlots;
use super::{Optimizer, Services};
use crate::classes::ClassId;
use nir::{DefnKind, GlobalId, Inst, Op, Pool, Val};
use rustc_hash::{FxHashMap, FxHashSet};

/// Elements of an array that a module constructed early may allocate.
const MAX_EARLY_ARRAY: i32 = 1024;

/// What is known about the whole program; nothing in a debug build.
#[derive(Default)]
pub struct Facts {
    pub interface_slots: InterfaceSlots,
    /// The modules without fields whose constructor does nothing: their instances are data of the
    /// executable (Scala Native's `Class.isConstantModule`).
    pub constant_modules: FxHashSet<GlobalId>,
    /// The modules whose constructor only fills objects it allocates, constructed before anything
    /// else runs: each use loads the instance without a check.
    pub early_modules: FxHashSet<GlobalId>,
    /// The only class with instances that is or extends each class and trait that has one.
    pub only_instances: FxHashMap<GlobalId, GlobalId>,
}

/// Finds the constant modules among `modules`.
pub fn constant_modules(
    optimizer: &mut Optimizer,
    services: &mut Services,
    modules: &[ClassId],
) -> FxHashSet<GlobalId> {
    let mut constant = FxHashSet::default();
    for &cls in modules {
        let class = optimizer.closed.classes.get(cls);
        let (name, fields) = (class.name, !class.fields.is_empty());
        if !fields && constructs_nothing(optimizer, services, name) {
            constant.insert(name);
        }
    }
    constant
}

/// Finds the modules among `modules` nobody can tell were constructed early: their optimized
/// constructor is one block that allocates objects and arrays of at most `MAX_EARLY_ARRAY`
/// elements and stores fields of these and of the module, and names no missing class, e.g. `object Cache { val a = new Array[Int](9) }`.
pub fn early_modules(
    optimizer: &mut Optimizer,
    services: &mut Services,
    modules: &[ClassId],
) -> FxHashSet<GlobalId> {
    let mut early = FxHashSet::default();
    for &cls in modules {
        let name = optimizer.closed.classes.get(cls).name;
        let constructor = services.world.member(name, "RE");
        if optimizer.closed.incomplete.contains(&constructor) {
            continue;
        }
        let body = optimizer.body(services, constructor);
        if body.is_some_and(|body| only_fills(&services.world.pool, &body.insts, name)) {
            early.insert(name);
        }
    }
    early
}

/// Whether `insts`, of the constructor of module `own`, are one block whose operations only allocate
/// and store fields.
fn only_fills(pool: &Pool, insts: &[Inst], own: GlobalId) -> bool {
    let [Inst::Label(..), operations @ .., Inst::Ret(_)] = insts else { return false };
    operations.iter().all(|inst| {
        let Inst::Let { op, .. } = inst else { return false };
        match op {
            Op::Classalloc { zone: None, .. } | Op::Fence(_) => true,
            Op::Module(name) => *name == own,
            Op::Fieldstore { obj, .. } => matches!(pool.val(*obj), Val::Local(..)),
            Op::Arrayalloc { init, zone: None, .. } => match pool.val(*init) {
                Val::Int(n) => (0..=MAX_EARLY_ARRAY).contains(n),
                Val::ArrayValue(_, elements) => elements.len() <= MAX_EARLY_ARRAY as usize,
                _ => false,
            },
            _ => false,
        }
    })
}

/// Whether module `name` has no constructor or one whose optimized body only returns.
fn constructs_nothing(optimizer: &mut Optimizer, services: &mut Services, name: GlobalId) -> bool {
    let constructor = services.world.member(name, "RE");
    let defined = services.world.defn(constructor).is_ok_and(|d| matches!(d.kind, DefnKind::Define { .. }));
    if !defined {
        return true;
    }
    let body = optimizer.body(services, constructor);
    body.is_some_and(|body| matches!(body.insts[..], [Inst::Label(..), Inst::Ret(_)]))
}
