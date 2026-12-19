//! Builds the optimized body of one method: its instructions in order, with those of the methods
//! inlined in place of their calls.

mod blocks;
mod boxing;
mod calls;
mod frame;
mod known;
mod slots;

use super::{Optimizer, Services};
use blocks::Ahead;
pub use blocks::{stands_for, taken};
use boxing::Boxed;
use calls::{Call, Return};
use frame::{Frame, Fresh, fits};
use nir::{Body, GlobalId, Inst, Local, MemoryOrder, Next, Op, PosId, StrId, Val, ValId};
use rustc_hash::{FxHashMap, FxHashSet};
pub use slots::can_move;

/// Optimizes `body` of method `g`, whose link-time conditions are decided, `again` if it was before.
pub fn inline(
    optimizer: &mut Optimizer,
    services: &mut Services,
    (g, body): (GlobalId, Body),
    again: bool,
) -> Body {
    let mut inliner = Inliner {
        optimizer,
        services,
        fresh: Fresh::default(),
        insts: Vec::with_capacity(body.insts.len()),
        positions: Vec::with_capacity(body.insts.len()),
        methods: FxHashMap::default(),
        allocated: FxHashSet::default(),
        addresses: FxHashSet::default(),
        slots: Vec::new(),
        boxes: FxHashMap::default(),
        arrivals: FxHashMap::default(),
        inlined: Vec::new(),
        pos: None,
        again,
    };
    inliner.method(&body, &mut Frame::new(Next::None), None);
    inliner.drop_unread(g);
    let Inliner { mut insts, mut positions, slots, .. } = inliner;
    for (inst, pos) in slots {
        insts.insert(1, inst);
        positions.insert(1, pos);
    }
    Body { insts, positions, local_names: Vec::new(), ..body }.reachable()
}

struct Inliner<'a, 's> {
    optimizer: &'a mut Optimizer,
    services: &'a mut Services<'s>,
    fresh: Fresh,
    insts: Vec<Inst>,
    positions: Vec<PosId>,
    /// The receiver and signature of each method looked up, by the local that holds it.
    methods: FxHashMap<u64, (ValId, StrId)>,
    /// The locals that hold an object allocated here.
    allocated: FxHashSet<u64>,
    /// The locals that hold the address of a field or a stack slot.
    addresses: FxHashSet<u64>,
    /// The `stackalloc`s of inlined methods, which belong at the start of the body.
    slots: Vec<(Inst, PosId)>,
    /// The primitive in each local that holds a box made here.
    boxes: FxHashMap<u64, Boxed>,
    /// The instructions that lead to each label not started yet.
    arrivals: FxHashMap<u64, Vec<usize>>,
    /// The methods being inlined, each called by the one before.
    inlined: Vec<GlobalId>,
    /// The position of the outermost call being inlined, which its instructions get.
    pos: Option<PosId>,
    again: bool,
}

impl Inliner<'_, '_> {
    fn emit(&mut self, inst: Inst, pos: PosId) {
        let at = self.insts.len();
        inst.for_each_successor(&mut |l| self.arrivals.entry(l.0).or_default().push(at));
        self.insts.push(inst);
        self.positions.push(self.pos.unwrap_or(pos));
    }

    /// Emits `op`, whose operands are those of the body being built; returns its local.
    fn emit_op(&mut self, op: Op, unwind: Next, pos: PosId) -> Local {
        let id = self.fresh.local();
        self.emit(Inst::Let { id, op, unwind, scope: 0 }, pos);
        id
    }

    fn val(&mut self, frame: &mut Frame, v: ValId) -> ValId {
        frame.val(&mut self.services.world.pool, &mut self.fresh, v)
    }

    /// Emits the instructions of `body`. With `ret` they are those of an inlined method, whose
    /// entry `enter` has emitted; gives its result if the instructions after the call follow
    /// without a block of their own.
    fn method(&mut self, body: &Body, frame: &mut Frame, ret: Option<&Return>) -> Option<ValId> {
        let mut open = true;
        let mut ahead = Ahead::new(body);
        for (n, (inst, &pos)) in body.insts.iter().zip(&body.positions).enumerate() {
            match inst {
                Inst::Label(..) if n == 0 && ret.is_some() => {}
                Inst::Label(l, params) => {
                    let again = n == 0 || ahead.leads_to(*l);
                    open = self.label((*l, params), again, frame, pos);
                }
                _ if !open => {}
                Inst::Let { id, op, unwind, .. } => open = self.op(*id, op, unwind, frame, pos),
                Inst::Ret(v) if ret.is_some() => {
                    let v = self.val(frame, *v);
                    let result = self.ret(n, v, ret?, pos);
                    if result.is_some() {
                        return result;
                    }
                }
                end => {
                    let end = frame.terminator(&mut self.services.world.pool, &mut self.fresh, end);
                    self.emit(taken(&self.services.world.pool, end), pos);
                }
            }
            ahead.pass(inst);
        }
        None
    }

    /// Emits the return at index `n` of an inlined method with result `v`; gives `v` if the
    /// instructions after the call follow.
    fn ret(&mut self, n: usize, v: ValId, ret: &Return, pos: PosId) -> Option<ValId> {
        if ret.fence {
            self.emit_op(Op::Fence(MemoryOrder::Release), Next::None, pos);
        }
        if ret.last == Some(n) && fits(&self.services.world.pool, v, ret.ty) {
            return Some(v);
        }
        self.emit(Inst::Jump(Next::Label(ret.to, vec![v])), pos);
        None
    }

    /// Emits operation `op` of local `id`, a copy as the value itself and a call perhaps inlined;
    /// returns whether control goes on after it.
    fn op(&mut self, id: Local, op: &Op, unwind: &Next, frame: &mut Frame, pos: PosId) -> bool {
        let op = op.map_operands(&mut |v| self.val(frame, v));
        if let Op::Copy(v) = op
            && !matches!(self.services.world.pool.val(v), Val::StructValue(_) | Val::ArrayValue(..))
        {
            frame.bind(id, v);
            return true;
        }
        let unwind = frame.handler(&mut self.services.world.pool, &mut self.fresh, unwind);
        if let Some(open) = self.boxing(id, &op, &unwind, frame, pos) {
            return open;
        }
        if self.evaluate(id, &op, frame) {
            return true;
        }
        match op {
            Op::Call { ty, ptr, args } => return self.call(Call { id, ty, ptr, args, unwind }, frame, pos),
            Op::As { ty, obj }
                if self.boxed_as(obj, ty)
                    || self.optimizer.closed.upcast(&self.services.world.pool, obj, ty) =>
            {
                frame.bind(id, obj);
                return true;
            }
            Op::Stackalloc { ty, n } if !self.inlined.is_empty() => {
                let slot = self.slot(ty, n, pos);
                frame.rename(id, slot);
                return true;
            }
            _ => {}
        }

        let new = self.emit_op(op, unwind, pos);
        match &self.insts[self.insts.len() - 1] {
            Inst::Let { op: Op::Method { obj, sig }, .. } => _ = self.methods.insert(new.0, (*obj, *sig)),
            Inst::Let { op: Op::Classalloc { .. }, .. } => _ = self.allocated.insert(new.0),
            Inst::Let { op: Op::Stackalloc { .. } | Op::Field { .. }, .. } => {
                _ = self.addresses.insert(new.0)
            }
            _ => {}
        }
        frame.rename(id, new);
        true
    }
}
