//! Boxed primitives: a box keeps its value, so unboxing it needs no call, and a box nobody reads
//! is not made.

use super::super::boxes::BoxMethod;
use super::Inliner;
use super::calls::Call;
use super::frame::{Frame, fits};
use nir::{DefnKind, GlobalId, Inst, Local, Next, Op, Pool, PosId, Type, TypeId, Val, ValId};
use rustc_hash::FxHashMap;

/// A primitive boxed in the body being built.
#[derive(Clone, Copy)]
pub struct Boxed {
    class: GlobalId,
    value: ValId,
}

/// Calls `f` with each local value `v` reads, those in the fields of an aggregate too.
fn for_each_local(pool: &Pool, v: ValId, f: &mut impl FnMut(u64)) {
    match pool.val(v) {
        Val::Local(l, _) => f(l.0),
        Val::StructValue(vs) | Val::ArrayValue(_, vs) => vs.iter().for_each(|&v| for_each_local(pool, v, f)),
        Val::Const(v) => for_each_local(pool, *v, f),
        _ => {}
    }
}

impl Inliner<'_, '_> {
    fn boxed(&self, v: ValId) -> Option<Boxed> {
        match self.services.world.pool.val(v) {
            Val::Local(l, _) => self.boxes.get(&l.0).copied(),
            _ => None,
        }
    }

    /// Emits `op` of local `id`, a `box` or `unbox`, as the call of the runtime's method for it;
    /// returns whether control goes on after it, `None` if there is no such method or `op` is
    /// another operation.
    pub fn boxing(
        &mut self,
        id: Local,
        op: &Op,
        unwind: &Next,
        frame: &mut Frame,
        pos: PosId,
    ) -> Option<bool> {
        let (Op::Box { ty, obj: v } | Op::Unbox { ty, obj: v }) = *op else { return None };
        let boxing = matches!(op, Op::Box { .. });
        let world = &mut *self.services.world;
        let Type::Ref { name, .. } = *world.pool.ty(ty) else { return None };
        let (owner, sig) = vm::box_method(world.pool.top_name(name), boxing)?;
        let owner = world.top(owner);
        let method = world.member(owner, &sig);
        let DefnKind::Define { ty, .. } = world.defn(method).ok()?.kind else { return None };
        let module = Type::Ref { name: owner, exact: true, nullable: false };
        let module = TypeId(world.pool.types.intern(module));
        let ptr = ValId(world.pool.vals.intern(Val::Global(method, ty)));

        let instance = self.emit_op(Op::Module(owner), unwind.clone(), pos);
        let instance = ValId(self.services.world.pool.vals.intern(Val::Local(instance, module)));
        let call = Call { id, ty, ptr, args: vec![instance, v], unwind: unwind.clone() };
        Some(self.call(call, frame, pos))
    }

    /// Emits `call` of `method` if that boxes, keeping it a call, or unboxes a primitive boxed
    /// here; gives the call back otherwise.
    pub fn box_call(
        &mut self,
        method: GlobalId,
        call: Call,
        frame: &mut Frame,
        pos: PosId,
    ) -> Result<(), Call> {
        let boxes = &self.optimizer.boxes;
        let within = self.optimizer.active.last().is_some_and(|g| boxes.contains_key(g));
        let (Some(&kind), Some(&arg), false) = (boxes.get(&method), call.args.last(), within) else {
            return Err(call);
        };
        match kind {
            BoxMethod::Box(class) => {
                let op = Op::Call { ty: call.ty, ptr: call.ptr, args: call.args };
                let new = self.emit_op(op, call.unwind, pos);
                self.boxes.insert(new.0, Boxed { class, value: arg });
                frame.rename(call.id, new);
                Ok(())
            }
            BoxMethod::Unbox(class) => {
                let pool = &self.services.world.pool;
                let result = |v| matches!(*pool.ty(call.ty), Type::Function(_, ty) if fits(pool, v, ty));
                match self.boxed(arg).filter(|b| b.class == class && result(b.value)) {
                    Some(b) => {
                        frame.bind(call.id, b.value);
                        Ok(())
                    }
                    None => Err(call),
                }
            }
        }
    }

    /// Determines whether `v` is a box made here whose class is or extends that of type `ty`.
    pub fn boxed_as(&self, v: ValId, ty: TypeId) -> bool {
        let (Some(boxed), Type::Ref { name, .. }) = (self.boxed(v), self.services.world.pool.ty(ty)) else {
            return false;
        };
        let classes = &self.optimizer.closed.classes;
        match (classes.find(boxed.class), classes.find(*name)) {
            (Some(class), Some(wanted)) => classes.get(class).ancestors.contains(&wanted),
            _ => false,
        }
    }

    /// Drops the boxes, allocations, comparisons and conversions whose result nothing reads.
    pub fn drop_unread(&mut self) {
        let pool = &self.services.world.pool;
        let mut reads: FxHashMap<u64, u32> = FxHashMap::default();
        for inst in &self.insts {
            inst.for_each_operand(&mut |v| {
                for_each_local(pool, v, &mut |l| *reads.entry(l).or_default() += 1)
            });
        }

        let mut kept = vec![true; self.insts.len()];
        for (inst, kept) in self.insts.iter().zip(&mut kept).rev() {
            let Inst::Let { id, op, .. } = inst else { continue };
            let pure = match op {
                Op::Call { .. } => self.boxes.contains_key(&id.0),
                Op::Method { obj, .. } => self.boxed(*obj).is_some(),
                op => matches!(op, Op::Classalloc { .. } | Op::Is { .. } | Op::Comp { .. } | Op::Conv { .. }),
            };
            if pure && reads.get(&id.0).is_none_or(|&n| n == 0) {
                *kept = false;
                inst.for_each_operand(&mut |v| {
                    for_each_local(pool, v, &mut |l| *reads.entry(l).or_default() -= 1)
                });
            }
        }
        let mut keep = kept.iter();
        self.insts.retain(|_| keep.next() == Some(&true));
        let mut keep = kept.iter();
        self.positions.retain(|_| keep.next() == Some(&true));
    }
}
