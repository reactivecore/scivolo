use super::{cycles::blocks_on_cycles, slots};
use nir::{Body, Inst, Local, Next, Op, Param, Pool, Type, TypeId, Val, ValId};

/// The body of blocks 0, 1, …, each with the blocks it may continue at: none (it returns), one or
/// two.
fn body(pool: &mut Pool, blocks: &[&[u64]]) -> Body {
    let value = |pool: &mut Pool, v| ValId(pool.vals.intern(v));
    let to = |l: u64| Next::Label(Local(l), vec![]);
    let mut insts = Vec::new();
    for (n, next) in blocks.iter().enumerate() {
        insts.push(Inst::Label(Local(n as u64), vec![]));
        insts.push(match **next {
            [] => Inst::Ret(value(pool, Val::Unit)),
            [l] => Inst::Jump(to(l)),
            [a, b] => Inst::If(value(pool, Val::True), to(a), to(b)),
            _ => unreachable!("at most two"),
        });
    }
    Body { insts, positions: vec![], local_names: vec![], scopes: vec![] }
}

fn on_cycles(blocks: &[&[u64]]) -> Vec<usize> {
    let on_cycles = blocks_on_cycles(&body(&mut Pool::default(), blocks));
    on_cycles.into_iter().enumerate().filter_map(|(n, c)| c.then_some(n)).collect()
}

#[test]
fn blocks_of_loops_are_on_cycles() {
    assert_eq!(on_cycles(&[&[1, 2], &[3], &[3], &[]]), [] as [usize; 0]);
    assert_eq!(on_cycles(&[&[1], &[2, 3], &[1], &[]]), [1, 2]);
    assert_eq!(on_cycles(&[&[1], &[1, 2], &[]]), [1]);
    // 3 lies between two loops.
    assert_eq!(on_cycles(&[&[1], &[2, 3], &[1], &[4], &[5, 6], &[4], &[]]), [1, 2, 4, 5]);
    // A loop in a loop, left from the inner one.
    assert_eq!(on_cycles(&[&[1], &[2, 5], &[3, 1], &[2, 4], &[], &[]]), [1, 2, 3]);
    // An unreachable block.
    assert_eq!(on_cycles(&[&[], &[0]]), [] as [usize; 0]);
}

#[test]
fn a_loop_through_a_handler_is_a_cycle() {
    let mut pool = Pool::default();
    let (ty, n) = (TypeId(pool.types.intern(Type::Long)), ValId(pool.vals.intern(Val::Size(1))));
    // Block 1 returns, or continues at its handler 2, which jumps back.
    let mut body = body(&mut pool, &[&[1], &[], &[1]]);
    let handler = Box::new(Next::Label(Local(2), vec![]));
    let unwind = Next::Unwind(Param { id: Local(101), ty }, handler);
    body.insts.insert(3, Inst::Let { id: Local(100), op: Op::Stackalloc { ty, n }, unwind, scope: 0 });

    assert_eq!(blocks_on_cycles(&body), [false, true, true]);
    assert!(slots(&pool, &body).is_empty());
}

#[test]
fn many_blocks_need_no_deep_stack() {
    let next: Vec<[u64; 1]> = (1..=200_000).map(|n| [n % 200_000]).collect();
    let blocks: Vec<&[u64]> = next.iter().map(|n| &n[..]).collect();
    assert_eq!(on_cycles(&blocks).len(), 200_000);
}

/// The slots of `stackalloc[Long](count)`, local 100 + n, at the start of each block n.
fn slots_of(count: Val, blocks: &[&[u64]]) -> Vec<(u64, u32)> {
    let mut pool = Pool::default();
    let (ty, n) = (TypeId(pool.types.intern(Type::Long)), ValId(pool.vals.intern(count)));
    let mut body = body(&mut pool, blocks);
    for (block, start) in (0..body.insts.len()).step_by(2).enumerate().rev() {
        let id = Local(100 + block as u64);
        let op = Op::Stackalloc { ty, n };
        body.insts.insert(start + 1, Inst::Let { id, op, unwind: Next::None, scope: 0 });
    }
    let mut slots: Vec<(u64, u32)> = slots(&pool, &body).into_iter().collect();
    slots.sort_unstable();
    slots
}

#[test]
fn a_fixed_stackalloc_outside_loops_is_a_slot() {
    let blocks: [&[u64]; 4] = [&[1], &[2, 3], &[1], &[]];
    for (count, bytes) in [(2, 16), (1, 8), (0, 8), (8192, 65536)] {
        assert_eq!(slots_of(Val::Int(count), &blocks), [(100, bytes), (103, bytes)]);
        assert_eq!(slots_of(Val::Long(count.into()), &blocks), [(100, bytes), (103, bytes)]);
        assert_eq!(slots_of(Val::Size(count as u64), &blocks), [(100, bytes), (103, bytes)]);
    }
}

#[test]
fn a_dynamic_or_large_count_is_no_slot() {
    let dynamic = Val::Local(Local(1), TypeId(0));
    for count in [dynamic, Val::Int(-1), Val::Long(-1), Val::Size(u64::MAX), Val::Size(8193)] {
        assert_eq!(slots_of(count, &[&[]]), []);
    }
}
