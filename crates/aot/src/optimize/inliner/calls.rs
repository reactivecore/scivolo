//! The calls of the body being built: made direct, and replaced by the body of their method.

use super::super::candidates::{Candidate, Site};
use super::Inliner;
use super::frame::{Frame, fits};
use nir::{Body, GlobalId, Inst, Local, Next, Op, Param, PosId, Type, TypeId, Val, ValId};
use std::rc::Rc;

/// A call whose operands and handler are those of the body being built.
pub struct Call {
    /// The local of the caller that holds the result.
    pub id: Local,
    pub ty: TypeId,
    pub ptr: ValId,
    pub args: Vec<ValId>,
    pub unwind: Next,
}

/// How an inlined method returns.
pub struct Return {
    /// The block after the call, whose parameter is the result.
    pub to: Local,
    /// The result type of the call.
    pub ty: TypeId,
    /// Whether a release fence belongs before each return.
    pub fence: bool,
    /// The index of the method's only return if that is its last instruction: the instructions
    /// after the call follow it without a block of their own.
    pub last: Option<usize>,
}

impl Inliner<'_, '_> {
    /// Emits `call`, direct if it can reach one method only, whose body is inlined if that is
    /// worthwhile; returns whether control goes on after it.
    pub fn call(&mut self, mut call: Call, frame: &mut Frame, pos: PosId) -> bool {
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
            call = match self.box_call(g, call, frame, pos) {
                Ok(()) => return true,
                Err(call) => call,
            };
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
            again: self.again,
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
        let id = self.fresh.local();
        let returned = match result {
            Some(v) => Some(Some(v)),
            None => self.start(ret.to, &[Param { id, ty }], pos).map(|passed| passed[0]),
        };
        match returned {
            Some(Some(v)) => frame.bind(call.id, v),
            Some(None) => frame.rename(call.id, id),
            None => {}
        }

        self.inlined.pop();
        self.pos = outer;
        returned.is_some()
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
