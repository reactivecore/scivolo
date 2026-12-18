// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   tools/src/main/scala/scala/scalanative/linker/Infos.scala
//! What the code generator may rely on in a release build.

use super::interface_slots::InterfaceSlots;
use super::{Optimizer, Services};
use crate::classes::ClassId;
use nir::{DefnKind, GlobalId, Inst};
use rustc_hash::{FxHashMap, FxHashSet};

/// What is known about the whole program; nothing in a debug build.
#[derive(Default)]
pub struct Facts {
    pub interface_slots: InterfaceSlots,
    /// The modules without fields whose constructor does nothing: their instances are data of the
    /// executable (Scala Native's `Class.isConstantModule`).
    pub constant_modules: FxHashSet<GlobalId>,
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
