//! The check of a body between the steps of the optimizer.

use super::for_each_local;
use crate::codegen::Dominators;
use nir::{Body, Inst, Local, Next, Pool};
use rustc_hash::FxHashMap;

/// A place in a body: the stretch of instructions it is in, which control leaves only at its end,
/// and the index of the instruction.
type Place = (u32, usize);

/// Finds what is wrong with `body`: a block or local defined twice, a block that does not end with a
/// jump, a jump to no block or with another number of values than the block has parameters, a local
/// read where control has not always passed its definition. The result of an instruction that throws
/// is not defined in its handler.
pub fn verify(pool: &Pool, body: &Body) -> Result<(), String> {
    let params = blocks(body)?;
    let (stretches, firsts) = stretches(body);
    let dominators = Dominators::new(&successors(body, &stretches, &firsts));

    let mut defined: FxHashMap<u64, Place> = FxHashMap::default();
    for (at, inst) in body.insts.iter().enumerate() {
        let mut define = |l: Local, place: Place| match defined.insert(l.0, place) {
            Some(_) => Err(format!("%{} is defined twice", l.0)),
            None => Ok(()),
        };
        match inst {
            Inst::Label(_, params) => params.iter().try_for_each(|p| define(p.id, (stretches[at], at)))?,
            Inst::Let { id, unwind, .. } => define(*id, (stretches[at] + u32::from(throws(unwind)), at))?,
            _ => {}
        }
    }

    for (at, inst) in body.insts.iter().enumerate() {
        let caught = caught(inst);
        let mut wrong = None;
        inst.for_each_operand(&mut |v| {
            for_each_local(pool, v, &mut |l| {
                let passed = defined.get(&l).is_some_and(|&(stretch, definition)| {
                    if stretch == stretches[at] {
                        definition < at
                    } else {
                        dominators.dominates(stretch, stretches[at])
                    }
                });
                if !passed && caught != Some(l) {
                    wrong = Some(l);
                }
            });
        });
        if let Some(l) = wrong {
            return Err(format!("instruction {at} reads %{l} where it is not defined"));
        }
        for_each_jump(inst, &mut |to, passed| match params.get(&to.0) {
            None => Err(format!("instruction {at} jumps to %{}, which is no block", to.0)),
            Some(&n) if n != passed => Err(format!("instruction {at} passes {passed} values to %{}", to.0)),
            Some(_) => Ok(()),
        })?;
    }
    Ok(())
}

/// The number of parameters of each block of `body`, whose blocks must end with a jump, a return or
/// a throw, and nowhere else have one.
fn blocks(body: &Body) -> Result<FxHashMap<u64, usize>, String> {
    let mut params = FxHashMap::default();
    let mut open = false;
    for (at, inst) in body.insts.iter().enumerate() {
        let label = matches!(inst, Inst::Label(..));
        if label == open {
            return Err(format!("instruction {at} follows a block's end or lacks one before it"));
        }
        if let Inst::Label(l, ps) = inst
            && params.insert(l.0, ps.len()).is_some()
        {
            return Err(format!("block %{} is defined twice", l.0));
        }
        open = matches!(inst, Inst::Label(..) | Inst::Let { .. });
    }
    if open { Err("the last block has no end".into()) } else { Ok(params) }
}

/// The stretch each instruction of `body` is in, and the first one of each block. A stretch ends
/// with its block or with an instruction that has a handler.
fn stretches(body: &Body) -> (Vec<u32>, FxHashMap<u64, u32>) {
    let (mut of, mut firsts) = (Vec::with_capacity(body.insts.len()), FxHashMap::default());
    let mut next = 0;
    for inst in &body.insts {
        if let Inst::Label(l, _) = inst {
            next += u32::from(!of.is_empty());
            firsts.insert(l.0, next);
        }
        of.push(next);
        next += u32::from(matches!(inst, Inst::Let { unwind, .. } if throws(unwind)));
    }
    (of, firsts)
}

/// The stretches control may be in after each stretch.
fn successors(body: &Body, stretches: &[u32], firsts: &FxHashMap<u64, u32>) -> Vec<Vec<u32>> {
    let count = stretches.last().map_or(0, |&last| last as usize + 1);
    let mut successors = vec![Vec::new(); count];
    for (inst, &stretch) in body.insts.iter().zip(stretches) {
        let to = &mut successors[stretch as usize];
        inst.for_each_successor(&mut |l| to.extend(firsts.get(&l.0)));
        if matches!(inst, Inst::Let { unwind, .. } if throws(unwind)) {
            to.push(stretch + 1);
        }
    }
    successors
}

fn throws(unwind: &Next) -> bool {
    unwind.label().is_some()
}

/// The local that holds the exception where `inst` jumps to its handler.
fn caught(inst: &Inst) -> Option<u64> {
    match inst {
        Inst::Let { unwind: Next::Unwind(p, _), .. }
        | Inst::Throw(_, Next::Unwind(p, _))
        | Inst::Unreachable(Next::Unwind(p, _)) => Some(p.id.0),
        _ => None,
    }
}

/// Calls `f` with the block and the number of values of each jump of `inst`.
fn for_each_jump(inst: &Inst, f: &mut impl FnMut(Local, usize) -> Result<(), String>) -> Result<(), String> {
    let mut next = |n: &Next| -> Result<(), String> {
        let mut n = n;
        while let Next::Unwind(_, to) | Next::Case(_, to) = n {
            n = to;
        }
        if let Next::Label(l, values) = n { f(*l, values.len()) } else { Ok(()) }
    };
    match inst {
        Inst::Let { unwind: n, .. } | Inst::Throw(_, n) | Inst::Unreachable(n) | Inst::Jump(n) => next(n),
        Inst::If(_, t, e) | Inst::LinktimeIf(_, t, e) => next(t).and_then(|()| next(e)),
        Inst::Switch(_, d, cases) => next(d).and_then(|()| cases.iter().try_for_each(next)),
        Inst::Label(..) | Inst::Ret(_) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::verify;
    use nir::{Body, Inst, Local, Next, Op, Param, Pool, Type, TypeId, Val, ValId};

    struct Bodies {
        pool: Pool,
        int: TypeId,
    }

    impl Bodies {
        fn new() -> Self {
            let mut pool = Pool::default();
            let int = TypeId(pool.types.intern(Type::Int));
            Bodies { pool, int }
        }

        fn local(&mut self, l: u64) -> ValId {
            ValId(self.pool.vals.intern(Val::Local(Local(l), self.int)))
        }

        fn label(&self, l: u64, params: &[u64]) -> Inst {
            Inst::Label(Local(l), params.iter().map(|&p| Param { id: Local(p), ty: self.int }).collect())
        }

        /// `id = copy of`, with handler `handler` if it is given.
        fn copy(&mut self, id: u64, of: u64, handler: Option<u64>) -> Inst {
            let caught = Param { id: Local(1000 + id), ty: self.int };
            let unwind =
                handler.map_or(Next::None, |h| Next::Unwind(caught, Box::new(Next::Label(Local(h), vec![]))));
            Inst::Let { id: Local(id), op: Op::Copy(self.local(of)), unwind, scope: 0 }
        }

        fn check(&self, insts: Vec<Inst>) -> Result<(), String> {
            let body = Body { insts, positions: vec![], local_names: vec![], scopes: vec![] };
            verify(&self.pool, &body)
        }
    }

    fn jump(l: u64, values: Vec<ValId>) -> Inst {
        Inst::Jump(Next::Label(Local(l), values))
    }

    #[test]
    fn a_definition_is_passed_on_every_way_to_its_uses() {
        let mut b = Bodies::new();
        let (x, y) = (b.local(10), b.local(20));
        let branch = Inst::If(x, Next::Label(Local(1), vec![]), Next::Label(Local(2), vec![]));
        let start = [b.label(0, &[10]), branch, b.label(1, &[]), b.copy(20, 10, None), jump(2, vec![])];
        let end = |b: &Bodies, v| [b.label(2, &[]), Inst::Ret(v)];

        assert_eq!(b.check([&start[..], &end(&b, x)].concat()), Ok(()));
        let wrong = b.check([&start[..], &end(&b, y)].concat());
        assert_eq!(wrong, Err("instruction 6 reads %20 where it is not defined".into()));
    }

    #[test]
    fn the_result_of_a_throwing_instruction_is_not_defined_in_its_handler() {
        let mut b = Bodies::new();
        let (before, result) = (b.local(20), b.local(30));
        let start = [b.label(0, &[10]), b.copy(20, 10, None), b.copy(30, 20, Some(1)), Inst::Ret(result)];

        assert_eq!(b.check([&start[..], &[b.label(1, &[]), Inst::Ret(before)]].concat()), Ok(()));
        assert!(b.check([&start[..], &[b.label(1, &[]), Inst::Ret(result)]].concat()).is_err());
    }

    #[test]
    fn blocks_and_jumps_fit_each_other() {
        let mut b = Bodies::new();
        let x = b.local(10);
        let (entry, target) = (b.label(0, &[10]), b.label(1, &[11]));
        let check = |insts: &[Inst]| b.check(insts.to_vec()).is_ok();

        assert!(check(&[entry.clone(), jump(1, vec![x]), target.clone(), Inst::Ret(x)]));
        assert!(!check(&[entry.clone(), jump(1, vec![]), target.clone(), Inst::Ret(x)]));
        assert!(!check(&[entry.clone(), jump(2, vec![x]), target.clone(), Inst::Ret(x)]));
        assert!(!check(&[entry.clone(), target.clone(), Inst::Ret(x)]));
        assert!(!check(&[entry.clone(), Inst::Ret(x), Inst::Ret(x)]));
        assert!(!check(&[entry.clone(), jump(0, vec![x]), entry, Inst::Ret(x)]));
        assert!(!check(&[target]));
    }
}
