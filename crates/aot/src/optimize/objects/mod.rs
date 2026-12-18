//! The objects a method creates: a load of a field that only the constructor assigns is the value
//! stored, and the fields of an object that stays in the method are variables of it.

mod fields;
mod settled;
mod variables;

pub use settled::SettledFields;

use super::closed_world::ClosedWorld;
use crate::codegen::Graph;
use nir::{Body, Comp, Inst, Op, Pool, Val, ValId};
use rustc_hash::FxHashSet;
use vm::World;

/// Simplifies what `body` does with the objects it creates; returns whether it changed, so that
/// calls on what was loaded can be looked at again.
pub fn simplify(world: &mut World, closed: &ClosedWorld, settled: &SettledFields, body: &mut Body) -> bool {
    let created = created(body);
    if created.is_empty() {
        return false;
    }
    let graph = Graph::new(body);
    let compared = decide_null_tests(&mut world.pool, &created, body);
    let loaded = fields::forward(&world.pool, closed, (settled, &created), &graph, body);
    let moved = variables::replace(&mut world.pool, &created, body);
    compared || loaded || moved
}

/// The locals that hold an object `body` creates.
fn created(body: &Body) -> FxHashSet<u64> {
    let created = body.insts.iter().filter_map(|inst| match inst {
        Inst::Let { id, op: Op::Classalloc { zone: None, .. }, .. } => Some(id.0),
        _ => None,
    });
    created.collect()
}

/// The object of `created` that `v` is.
fn object(pool: &Pool, created: &FxHashSet<u64>, v: ValId) -> Option<u64> {
    match pool.val(v) {
        Val::Local(l, _) if created.contains(&l.0) => Some(l.0),
        _ => None,
    }
}

/// Decides the comparisons of objects of `created` with null; returns whether there were any.
fn decide_null_tests(pool: &mut Pool, created: &FxHashSet<u64>, body: &mut Body) -> bool {
    let [yes, no] = [Val::True, Val::False].map(|v| ValId(pool.vals.intern(v)));
    let mut changed = false;
    for inst in &mut body.insts {
        let Inst::Let { op, .. } = inst else { continue };
        let Op::Comp { comp: comp @ (Comp::Ieq | Comp::Ine), l, r, .. } = *op else { continue };
        let null = |v: ValId| matches!(pool.val(v), Val::Null);
        let of = |v: ValId| object(pool, created, v).is_some();
        if (of(l) && null(r)) || (null(l) && of(r)) {
            *op = Op::Copy(if matches!(comp, Comp::Ine) { yes } else { no });
            changed = true;
        }
    }
    changed
}
