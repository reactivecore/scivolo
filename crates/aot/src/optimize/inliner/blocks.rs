//! The blocks of the body being built: one that nothing reaches is left out, and what all ways into
//! a block pass for a parameter stands for it.

use super::super::closed_world::ClosedWorld;
use super::Inliner;
use super::frame::Frame;
use nir::{Body, Inst, Local, Next, Param, Pool, PosId, Type, TypeId, Val, ValId};
use rustc_hash::FxHashMap;

/// How many jumps, branches and handlers of one method still lead to each of its labels, counted
/// down as its instructions are passed.
pub struct Ahead(FxHashMap<u64, usize>);

impl Ahead {
    pub fn new(body: &Body) -> Self {
        let mut ahead = FxHashMap::default();
        for inst in &body.insts {
            inst.for_each_successor(&mut |l| *ahead.entry(l.0).or_default() += 1);
        }
        Ahead(ahead)
    }

    /// Records that `inst` has been emitted or left out.
    pub fn pass(&mut self, inst: &Inst) {
        inst.for_each_successor(&mut |l| _ = self.0.get_mut(&l.0).map(|n| *n -= 1));
    }

    /// Whether an instruction that was not passed leads to `l`, e.g. the jump back of a loop.
    pub fn leads_to(&self, l: Local) -> bool {
        self.0.get(&l.0).is_some_and(|&n| n > 0)
    }
}

impl Inliner<'_, '_> {
    /// Emits the label `l` of the method in `frame` with `params`, to which instructions lead that are
    /// not emitted yet if `again`; returns whether anything leads there.
    pub fn label(
        &mut self,
        (l, params): (Local, &[Param]),
        again: bool,
        frame: &mut Frame,
        pos: PosId,
    ) -> bool {
        let label = frame.label(&mut self.fresh, l);
        let new = frame.params(&mut self.fresh, params);
        if again {
            self.emit(Inst::Label(label, new), pos);
            return true;
        }
        let Some(passed) = self.start(label, &new, pos) else { return false };
        for (p, v) in params.iter().zip(passed) {
            if let Some(v) = v {
                frame.bind(p.id, v);
            }
        }
        true
    }

    /// Starts block `label` with `params`, to which only instructions emitted before lead; gives for
    /// each parameter the value that stands for it, which is then none of the block, or `None` if
    /// nothing leads there. The block goes on with the one before it if only that leads there.
    pub fn start(&mut self, label: Local, params: &[Param], pos: PosId) -> Option<Vec<Option<ValId>>> {
        let mut arrivals = self.arrivals.remove(&label.0)?;
        arrivals.dedup();
        let passed: Vec<Option<ValId>> =
            params.iter().enumerate().map(|(n, p)| self.passed(label, &arrivals, n, p.ty)).collect();
        let mut kept = passed.iter().map(Option::is_none);
        let left: Vec<Param> = params.iter().copied().filter(|_| kept.next() == Some(true)).collect();
        for &at in &arrivals {
            for_each_jump(&mut self.insts[at], label, &mut |args| {
                let mut kept = passed.iter().map(Option::is_none);
                args.retain(|_| kept.next() == Some(true));
            });
        }

        let follows = matches!(self.insts.last(), Some(Inst::Jump(Next::Label(to, _))) if *to == label);
        if follows && arrivals.len() == 1 && left.is_empty() {
            self.insts.pop();
            self.positions.pop();
        } else {
            self.emit(Inst::Label(label, left), pos);
        }
        Some(passed)
    }

    /// The value all instructions at `arrivals` pass for parameter `n` of `label`, of type `ty`, if
    /// it is the same and may stand for it.
    fn passed(&self, label: Local, arrivals: &[usize], n: usize, ty: TypeId) -> Option<ValId> {
        let mut values = Vec::new();
        for &at in arrivals {
            for_each_arrival(&self.insts[at], label, &mut |args| values.push(args.map(|args| args[n])));
        }
        let first = values.first().copied().flatten()?;
        let same = values.iter().all(|&v| v == Some(first));
        (same && stands_for(&self.services.world.pool, &self.optimizer.closed, first, ty)).then_some(first)
    }
}

/// Whether `v` may be read where a value of type `ty` was: a primitive of that type, null for an
/// object or a pointer, or a local whose static type is `ty` or a class that extends it.
pub fn stands_for(pool: &Pool, closed: &ClosedWorld, v: ValId, ty: TypeId) -> bool {
    match pool.val(v) {
        Val::Local(_, of) if *of == ty => !matches!(pool.ty(ty), Type::Unit),
        Val::Local(..) => closed.upcast(pool, v, ty),
        Val::Null => matches!(pool.ty(ty), Type::Ref { .. } | Type::Array { .. } | Type::Ptr),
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

/// Calls `f` with the arguments `inst` passes to `label`, `None` if it goes there as to a handler,
/// whose arguments exist on the way there only.
fn for_each_arrival(inst: &Inst, label: Local, f: &mut impl FnMut(Option<&Vec<ValId>>)) {
    let mut to = |next: &Next| match next {
        Next::Label(l, args) if *l == label => f(Some(args)),
        Next::Case(_, next) => {
            if let Next::Label(l, args) = &**next
                && *l == label
            {
                f(Some(args));
            }
        }
        Next::Unwind(..) => f(None),
        _ => {}
    };
    match inst {
        Inst::Jump(next) | Inst::Throw(_, next) | Inst::Unreachable(next) => to(next),
        Inst::Let { unwind, .. } => to(unwind),
        Inst::If(_, then, els) => [then, els].into_iter().for_each(to),
        Inst::Switch(_, default, cases) => std::iter::once(default).chain(cases).for_each(to),
        _ => {}
    }
}

/// Calls `f` with the arguments `inst`, no handler, passes to `label`.
fn for_each_jump(inst: &mut Inst, label: Local, f: &mut impl FnMut(&mut Vec<ValId>)) {
    let mut to = |next: &mut Next| {
        let next = if let Next::Case(_, next) = next { next } else { next };
        if let Next::Label(l, args) = next
            && *l == label
        {
            f(args);
        }
    };
    match inst {
        Inst::Jump(next) => to(next),
        Inst::If(_, then, els) => [then, els].into_iter().for_each(to),
        Inst::Switch(_, default, cases) => std::iter::once(default).chain(cases).for_each(to),
        _ => {}
    }
}

/// The end of a block, `end`, as a jump if it branches on a constant.
pub fn taken(pool: &Pool, end: Inst) -> Inst {
    match end {
        Inst::If(c, then, _) if matches!(pool.val(c), Val::True) => Inst::Jump(then),
        Inst::If(c, _, els) if matches!(pool.val(c), Val::False) => Inst::Jump(els),
        Inst::Switch(v, default, cases) if matches!(pool.val(v), Val::Int(_)) => {
            let case = cases.into_iter().find_map(|case| match case {
                Next::Case(of, to) if of == v => Some(*to),
                _ => None,
            });
            Inst::Jump(case.unwrap_or(default))
        }
        end => end,
    }
}
