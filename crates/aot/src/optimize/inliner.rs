//! Builds the optimized body of one method: its instructions in order, with those of the methods
//! inlined in place of their calls.

use super::candidates::{Candidate, Site};
use super::frame::{Frame, Fresh, fits};
use super::{Optimizer, Services};
use nir::{
    Body, GlobalId, Inst, Local, MemoryOrder, Next, Op, Param, PosId, StrId, Type, TypeId, Val, ValId,
};
use rustc_hash::{FxHashMap, FxHashSet};
use std::rc::Rc;

/// Optimizes `body`, whose link-time conditions are decided.
pub fn inline(optimizer: &mut Optimizer, services: &mut Services, body: Body) -> Body {
    let mut inliner = Inliner {
        optimizer,
        services,
        fresh: Fresh::default(),
        insts: Vec::with_capacity(body.insts.len()),
        positions: Vec::with_capacity(body.insts.len()),
        methods: FxHashMap::default(),
        allocated: FxHashSet::default(),
        inlined: Vec::new(),
        pos: None,
    };
    inliner.method(&body, &mut Frame::new(Next::None), None);
    let Inliner { insts, positions, .. } = inliner;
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
    /// The methods being inlined, each called by the one before.
    inlined: Vec<GlobalId>,
    /// The position of the outermost call being inlined, which its instructions get.
    pos: Option<PosId>,
}

/// A call whose operands and handler are those of the body being built.
struct Call {
    /// The local of the caller that holds the result.
    id: Local,
    ty: TypeId,
    ptr: ValId,
    args: Vec<ValId>,
    unwind: Next,
}

/// How an inlined method returns.
struct Return {
    /// The block after the call, whose parameter is the result.
    to: Local,
    /// The result type of the call.
    ty: TypeId,
    /// Whether a release fence belongs before each return.
    fence: bool,
    /// The index of the method's only return if that is its last instruction: the instructions
    /// after the call follow it without a block of their own.
    last: Option<usize>,
}

impl Inliner<'_, '_> {
    fn emit(&mut self, inst: Inst, pos: PosId) {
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
        for (n, (inst, &pos)) in body.insts.iter().zip(&body.positions).enumerate() {
            match inst {
                Inst::Label(..) if n == 0 && ret.is_some() => {}
                Inst::Label(l, params) => {
                    open = true;
                    let label = frame.label(&mut self.fresh, *l);
                    let params = frame.params(&mut self.fresh, params);
                    self.emit(Inst::Label(label, params), pos);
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
                    self.emit(end, pos);
                }
            }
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
        if let Op::Call { ty, ptr, args } = op {
            return self.call(Call { id, ty, ptr, args, unwind }, frame, pos);
        }

        let new = self.emit_op(op, unwind, pos);
        match &self.insts[self.insts.len() - 1] {
            Inst::Let { op: Op::Method { obj, sig }, .. } => _ = self.methods.insert(new.0, (*obj, *sig)),
            Inst::Let { op: Op::Classalloc { .. }, .. } => _ = self.allocated.insert(new.0),
            _ => {}
        }
        frame.rename(id, new);
        true
    }

    /// Emits `call`, direct if it can reach one method only, whose body is inlined if that is
    /// worthwhile; returns whether control goes on after it.
    fn call(&mut self, mut call: Call, frame: &mut Frame, pos: PosId) -> bool {
        let world = &mut *self.services.world;
        let target = match *world.pool.val(call.ptr) {
            Val::Global(g, _) => Some(g),
            Val::Local(l, _) => {
                let method = self.methods.get(&l.0);
                method.and_then(|&(obj, sig)| self.optimizer.closed.target(world, obj, sig))
            }
            _ => None,
        };
        if let Some(g) = target {
            call.ptr = ValId(world.pool.vals.intern(Val::Global(g, call.ty)));
            if let Some(candidate) = self.chosen(g, &call) {
                return self.enter(g, &candidate, call, frame, pos);
            }
        }
        let op = Op::Call { ty: call.ty, ptr: call.ptr, args: call.args };
        let new = self.emit_op(op, call.unwind, pos);
        frame.rename(call.id, new);
        true
    }

    /// Method `g` if `call` of it is to be inlined.
    fn chosen(&mut self, g: GlobalId, call: &Call) -> Option<Rc<Candidate>> {
        if self.inlined.contains(&g) {
            return None;
        }
        let candidate = self.optimizer.candidate(self.services, g)?;
        let pool = &self.services.world.pool;
        let fresh = |v: &ValId| matches!(pool.val(*v), Val::Local(l, _) if self.allocated.contains(&l.0));
        let site = Site {
            fresh_args: call.args.iter().any(fresh),
            caller: self.insts.len(),
            depth: self.inlined.len(),
        };
        candidate.inlined(self.optimizer.mode, &site).then_some(candidate)
    }

    /// Emits the body of method `g`, which is `candidate`, in place of `call`; returns whether
    /// control goes on after it.
    fn enter(
        &mut self,
        g: GlobalId,
        candidate: &Candidate,
        call: Call,
        frame: &mut Frame,
        pos: PosId,
    ) -> bool {
        let Type::Function(_, ty) = *self.services.world.pool.ty(call.ty) else {
            unreachable!("a call of a function type")
        };
        let outer = self.pos;
        self.pos = outer.or(Some(pos));
        self.inlined.push(g);
        let body = &candidate.body;
        let mut inner = Frame::new(call.unwind);
        self.entry(body, &call.args, &mut inner, pos);

        let returns = || body.insts.iter().enumerate().filter(|(_, i)| matches!(i, Inst::Ret(_)));
        let last = returns().next().map(|(n, _)| n).filter(|&n| n + 1 == body.insts.len());
        let ret = Return { to: self.fresh.local(), ty, fence: candidate.fence, last };
        let result = self.method(body, &mut inner, Some(&ret));
        let returned = returns().next().is_some();
        match result {
            Some(v) => frame.bind(call.id, v),
            None if returned => {
                let id = self.fresh.local();
                self.emit(Inst::Label(ret.to, vec![Param { id, ty }]), pos);
                frame.rename(call.id, id);
            }
            None => {}
        }

        self.inlined.pop();
        self.pos = outer;
        returned
    }

    /// Lets the parameters of `body` stand for `args`. Parameters whose argument needs a
    /// conversion, and all if the body jumps back to its entry, stay parameters of a block.
    fn entry(&mut self, body: &Body, args: &[ValId], frame: &mut Frame, pos: PosId) {
        let Some(Inst::Label(entry, params)) = body.insts.first() else { unreachable!("an entry block") };
        let mut jumps_back = false;
        for inst in &body.insts {
            inst.for_each_successor(&mut |l| jumps_back |= l.0 == entry.0);
        }
        let (mut kept, mut passed) = (Vec::new(), Vec::new());
        for (p, &arg) in params.iter().zip(args) {
            if !jumps_back && fits(&self.services.world.pool, arg, p.ty) {
                frame.bind(p.id, arg);
            } else {
                kept.push(*p);
                passed.push(arg);
            }
        }
        if jumps_back || !kept.is_empty() {
            let label = frame.label(&mut self.fresh, *entry);
            self.emit(Inst::Jump(Next::Label(label, passed)), pos);
            let kept = frame.params(&mut self.fresh, &kept);
            self.emit(Inst::Label(label, kept), pos);
        }
    }
}
