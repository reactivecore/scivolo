//! The stack slots of inlined methods, which a loop around the call uses again.

use super::Inliner;
use crate::codegen;
use nir::{Body, Inst, Local, Next, Op, Pool, PosId, Type, TypeId, Val, ValId};

impl Inliner<'_, '_> {
    /// Adds a slot of the frame for the `stackalloc` of `n` values of type `ty` in an inlined method
    /// and emits the store that clears it; returns the local with its address.
    pub fn slot(&mut self, ty: TypeId, n: ValId, pos: PosId) -> Local {
        let id = self.fresh.local();
        let alloc = Inst::Let { id, op: Op::Stackalloc { ty, n }, unwind: Next::None, scope: 0 };
        self.slots.push((alloc, self.pos.unwrap_or(pos)));
        self.addresses.insert(id.0);

        let pool = &mut self.services.world.pool;
        let ptr = TypeId(pool.types.intern(Type::Ptr));
        let ptr = ValId(pool.vals.intern(Val::Local(id, ptr)));
        let value = ValId(pool.vals.intern(Val::Zero(ty)));
        self.emit_op(Op::Store { ty, ptr, value, order: None }, Next::None, pos);
        id
    }
}

/// Determines whether the `stackalloc`s of `body` can be slots of a caller's frame: each is of one
/// number or address and runs at most once per call.
pub fn can_move(pool: &Pool, body: &Body) -> bool {
    let mut allocs = body.insts.iter().filter_map(|inst| match inst {
        Inst::Let { id, op: Op::Stackalloc { ty, n }, .. } => Some((id, *ty, *n)),
        _ => None,
    });
    let Some(first) = allocs.next() else { return true };
    let slots = codegen::stack_slots(pool, body);
    let one = |n| matches!(pool.val(n), Val::Int(1) | Val::Long(1) | Val::Size(1));
    std::iter::once(first)
        .chain(allocs)
        .all(|(id, ty, n)| slots.contains_key(&id.0) && one(n) && is_number(pool, ty))
}

fn is_number(pool: &Pool, ty: TypeId) -> bool {
    use Type::{Bool, Byte, Char, Double, Float, Int, Long, Ptr, Short, Size};
    matches!(pool.ty(ty), Bool | Byte | Char | Double | Float | Int | Long | Ptr | Short | Size)
}
