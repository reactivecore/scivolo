//! Conditions made of others, as of `&&`, `||` and inlined tests: where a block only branches on a
//! value it is passed, each way into it branches itself, and `!` swaps the sides.

use super::for_each_local;
use super::inliner::taken;
use nir::{Bin, Body, Inst, Local, Next, Op, Param, Pool, Val, ValId};
use rustc_hash::FxHashMap;

/// Blocks that only branch, one after the other, a way is followed through at most.
const MAX_STEPS: usize = 4;

/// A block that only branches on one of its parameters, which nothing else reads.
struct Test {
    params: Vec<Local>,
    branch: Inst,
}

/// Rewrites `body` so that a jump to a block that only branches on a value the jump passes, as
/// `if (a && b)` ends in, branches on that value instead, or goes to the side a constant decides.
pub fn forward(pool: &Pool, mut body: Body) -> Body {
    for _ in 0..MAX_STEPS {
        let mut changed = swap_negated(pool, &mut body);
        let tests = tests(pool, &body);
        for inst in &mut body.insts {
            if let Some(new) = forwarded(pool, &tests, inst) {
                *inst = new;
                changed = true;
            }
        }
        if !changed {
            break;
        }
        body = body.reachable();
    }
    body
}

/// Lets each branch of `body` on `!c` branch on `c` with its sides swapped, and drops the negations
/// nothing reads then, so that nothing may lead to their handlers; returns whether it dropped one.
fn swap_negated(pool: &Pool, body: &mut Body) -> bool {
    let negated = |inst: &Inst| match inst {
        Inst::Let { id, op: Op::Bin { bin: Bin::Xor, l, r, .. }, .. } => match (pool.val(*l), pool.val(*r)) {
            (Val::True, _) => Some((id.0, *r)),
            (_, Val::True) => Some((id.0, *l)),
            _ => None,
        },
        _ => None,
    };
    let negations: FxHashMap<u64, ValId> = body.insts.iter().filter_map(negated).collect();
    if negations.is_empty() {
        return false;
    }

    for inst in &mut body.insts {
        let Inst::If(c, then, els) = inst else { continue };
        while let Val::Local(l, _) = pool.val(*c)
            && let Some(&of) = negations.get(&l.0)
        {
            *c = of;
            std::mem::swap(then, els);
        }
    }
    let reads = reads(pool, body);
    let kept: Vec<bool> =
        body.insts.iter().map(|inst| negated(inst).is_none_or(|(l, _)| reads.contains_key(&l))).collect();
    let mut keep = kept.iter();
    body.insts.retain(|_| keep.next() == Some(&true));
    let mut keep = kept.iter();
    body.positions.retain(|_| keep.next() == Some(&true));
    kept.contains(&false)
}

/// How often each local is read in `body`.
fn reads(pool: &Pool, body: &Body) -> FxHashMap<u64, usize> {
    let mut reads = FxHashMap::default();
    for inst in &body.insts {
        inst.for_each_operand(&mut |v| for_each_local(pool, v, &mut |l| *reads.entry(l).or_default() += 1));
    }
    reads
}

/// The tests of `body` by label.
fn tests(pool: &Pool, body: &Body) -> FxHashMap<u64, Test> {
    let reads = reads(pool, body);
    let found = body.insts.windows(2).skip(1).filter_map(|pair| {
        let [Inst::Label(label, params), branch @ Inst::If(c, then, els)] = pair else { return None };
        let on_param = params.iter().any(|p| is(pool, *c, p.id));
        let leaves = [then, els].iter().all(|to| matches!(to, Next::Label(l, _) if l != label));
        let own = |p: &Param| {
            let mut here = 0;
            branch.for_each_operand(&mut |v| here += usize::from(is(pool, v, p.id)));
            reads.get(&p.id.0).copied().unwrap_or(0) == here
        };
        let test = || Test { params: params.iter().map(|p| p.id).collect(), branch: branch.clone() };
        (on_param && leaves && params.iter().all(own)).then(|| (label.0, test()))
    });
    found.collect()
}

/// Whether `v` is local `l`.
fn is(pool: &Pool, v: ValId, l: Local) -> bool {
    matches!(pool.val(v), Val::Local(of, _) if *of == l)
}

/// What `inst`, the end of a block, becomes, if it goes to one of `tests` that can be done in it.
fn forwarded(pool: &Pool, tests: &FxHashMap<u64, Test>, inst: &Inst) -> Option<Inst> {
    let decided = |next: &Next| match branch(pool, tests, next)? {
        Inst::Jump(to) => Some(to),
        _ => None,
    };
    match inst {
        Inst::Jump(next) => branch(pool, tests, next),
        Inst::If(c, then, els) => {
            let (new_then, new_els) = (decided(then), decided(els));
            if new_then.is_none() && new_els.is_none() {
                return None;
            }
            let side = |new: Option<Next>, old: &Next| new.unwrap_or_else(|| old.clone());
            Some(Inst::If(*c, side(new_then, then), side(new_els, els)))
        }
        _ => None,
    }
}

/// What the test `next` goes to does with the values it is passed.
fn branch(pool: &Pool, tests: &FxHashMap<u64, Test>, next: &Next) -> Option<Inst> {
    let Next::Label(label, args) = next else { return None };
    let test = tests.get(&label.0)?;
    let passed = |v: ValId| test.params.iter().position(|&p| is(pool, v, p)).map_or(v, |n| args[n]);
    let side = |to: &Next| match to {
        Next::Label(l, args) => Next::Label(*l, args.iter().map(|&v| passed(v)).collect()),
        to => to.clone(),
    };
    let Inst::If(c, then, els) = &test.branch else { return None };
    Some(taken(pool, Inst::If(passed(*c), side(then), side(els))))
}

#[cfg(test)]
mod tests {
    use super::forward;
    use nir::{Bin, Body, Inst, Local, Next, Op, Param, Pool, PosId, Type, TypeId, Val, ValId};

    struct Bodies {
        pool: Pool,
        bool: TypeId,
    }

    impl Bodies {
        fn new() -> Self {
            let mut pool = Pool::default();
            let bool = TypeId(pool.types.intern(Type::Bool));
            Bodies { pool, bool }
        }

        fn val(&mut self, v: Val) -> ValId {
            ValId(self.pool.vals.intern(v))
        }

        fn local(&mut self, l: u64) -> ValId {
            self.val(Val::Local(Local(l), self.bool))
        }

        fn label(&self, l: u64, params: &[u64]) -> Inst {
            Inst::Label(Local(l), params.iter().map(|&p| Param { id: Local(p), ty: self.bool }).collect())
        }

        fn forward(&self, insts: Vec<Inst>) -> Vec<Inst> {
            let positions = vec![PosId(0); insts.len()];
            forward(&self.pool, Body { insts, positions, local_names: vec![], scopes: vec![] }).insts
        }
    }

    fn to(l: u64, args: Vec<ValId>) -> Next {
        Next::Label(Local(l), args)
    }

    /// `if (a && b) a else b`, whose parts meet in block 3.
    fn and(b: &mut Bodies, after: ValId) -> Vec<Inst> {
        let (a, c, met, no) = (b.local(10), b.local(11), b.local(30), b.val(Val::False));
        vec![
            b.label(0, &[10, 11]),
            Inst::If(a, to(1, vec![]), to(2, vec![])),
            b.label(1, &[]),
            Inst::Jump(to(3, vec![c])),
            b.label(2, &[]),
            Inst::Jump(to(3, vec![no])),
            b.label(3, &[30]),
            Inst::If(met, to(4, vec![]), to(5, vec![])),
            b.label(4, &[]),
            Inst::Ret(after),
            b.label(5, &[]),
            Inst::Ret(c),
        ]
    }

    #[test]
    fn each_way_to_a_condition_branches_itself() {
        let mut b = Bodies::new();
        let (a, c) = (b.local(10), b.local(11));
        let insts = and(&mut b, a);
        let mut expected = insts.clone();
        expected[3] = Inst::If(c, to(4, vec![]), to(5, vec![]));
        expected[5] = Inst::Jump(to(5, vec![]));
        expected.drain(6..8);
        assert_eq!(format!("{:?}", b.forward(insts)), format!("{expected:?}"));
    }

    #[test]
    fn a_negated_condition_swaps_the_sides() {
        let mut b = Bodies::new();
        let (a, not, yes) = (b.local(10), b.local(11), b.val(Val::True));
        for (l, r) in [(yes, a), (a, yes)] {
            let op = Op::Bin { bin: Bin::Xor, ty: b.bool, l, r };
            let mut insts = vec![
                b.label(0, &[10]),
                Inst::Let { id: Local(11), op, unwind: Next::None, scope: 0 },
                Inst::If(not, to(1, vec![]), to(2, vec![])),
                b.label(1, &[]),
                Inst::Ret(a),
                b.label(2, &[]),
                Inst::Ret(yes),
            ];
            let rewritten = b.forward(insts.clone());
            insts[2] = Inst::If(a, to(2, vec![]), to(1, vec![]));
            insts.remove(1);
            assert_eq!(format!("{rewritten:?}"), format!("{insts:?}"));
        }
    }

    #[test]
    fn the_handler_of_a_dropped_negation_goes() {
        let mut b = Bodies::new();
        let (a, not, yes) = (b.local(10), b.local(11), b.val(Val::True));
        let op = Op::Bin { bin: Bin::Xor, ty: b.bool, l: yes, r: a };
        let caught = Param { id: Local(12), ty: b.bool };
        let unwind = Next::Unwind(caught, Box::new(to(3, vec![])));
        let mut insts = vec![
            b.label(0, &[10]),
            Inst::Let { id: Local(11), op, unwind, scope: 0 },
            Inst::If(not, to(1, vec![]), to(2, vec![])),
            b.label(1, &[]),
            Inst::Ret(a),
            b.label(2, &[]),
            Inst::Ret(yes),
            b.label(3, &[]),
            Inst::Ret(a),
        ];
        let rewritten = b.forward(insts.clone());
        insts[2] = Inst::If(a, to(2, vec![]), to(1, vec![]));
        insts.truncate(7);
        insts.remove(1);
        assert_eq!(format!("{rewritten:?}"), format!("{insts:?}"));
    }

    #[test]
    fn a_condition_read_later_stays() {
        let mut b = Bodies::new();
        let met = b.local(30);
        let insts = and(&mut b, met);
        assert_eq!(format!("{:?}", b.forward(insts.clone())), format!("{insts:?}"));
    }
}
