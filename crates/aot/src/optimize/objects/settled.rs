//! The fields that keep the value their constructor gives them.

use crate::tables;
use nir::{DefnKind, GlobalId, Inst, Op, Val};
use rustc_hash::FxHashSet;
use vm::World;

/// The fields that one instruction of the whole program stores, in a constructor of their class and
/// to the object constructed: `val`s, parameters and what closures capture. A field whose address is
/// taken, e.g. by an atomic update, is none, nor is the one the collector clears.
pub struct SettledFields(FxHashSet<GlobalId>);

impl SettledFields {
    /// Finds the settled fields of a program whose functions are `functions`.
    pub fn find(world: &mut World, functions: &FxHashSet<GlobalId>) -> Self {
        let (mut settled, mut others) = (FxHashSet::default(), FxHashSet::default());
        others.insert(tables::referent(world));
        for &g in functions {
            let Ok(defn) = world.defn(g) else { continue };
            let DefnKind::Define { body, .. } = &defn.kind else { continue };
            let constructor = world.pool.member_sig(g).is_some_and(|s| s.starts_with('R'));
            let this = match body.insts.first() {
                Some(Inst::Label(_, params)) if constructor => params.first().map(|p| p.id),
                _ => None,
            };
            for inst in &body.insts {
                match inst {
                    Inst::Let { op: Op::Fieldstore { obj, name, .. }, .. } => {
                        let own = matches!(world.pool.val(*obj), Val::Local(l, _) if Some(*l) == this)
                            && world.owner(*name) == world.owner(g);
                        if !own || !settled.insert(*name) {
                            others.insert(*name);
                        }
                    }
                    Inst::Let { op: Op::Field { name, .. }, .. } => _ = others.insert(*name),
                    _ => {}
                }
            }
        }
        settled.retain(|name| !others.contains(name));
        SettledFields(settled)
    }

    /// Determines whether field `name` keeps the value its constructor gives it.
    pub fn has(&self, name: GlobalId) -> bool {
        self.0.contains(&name)
    }
}
