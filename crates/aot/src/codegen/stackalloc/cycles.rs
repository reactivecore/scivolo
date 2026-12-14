//! The blocks of a body that can run more than once.

use nir::{Body, Inst};
use std::collections::HashMap;

/// Determines, for each block of `body` in order, whether control can come back to it: whether it
/// lies on a cycle of the control flow graph, handlers and both branches of a `linktime if`
/// included. Takes time linear in the size of `body`.
pub fn blocks_on_cycles(body: &Body) -> Vec<bool> {
    let (successors, predecessors) = edges(body);

    // Kosaraju's algorithm: the strongly connected components are the blocks reached backwards
    // from the last finished ones.
    let mut component = vec![None; successors.len()];
    for &root in finished(&successors).iter().rev() {
        let mut work = vec![root];
        while let Some(block) = work.pop() {
            if component[block].is_none() {
                component[block] = Some(root);
                work.extend(&predecessors[block]);
            }
        }
    }

    let stays = |(block, to): (usize, &Vec<usize>)| to.iter().any(|&s| component[s] == component[block]);
    successors.iter().enumerate().map(stays).collect()
}

/// The successors and the predecessors of each block.
fn edges(body: &Body) -> (Vec<Vec<usize>>, Vec<Vec<usize>>) {
    let labels = body.insts.iter().filter_map(|i| match i {
        Inst::Label(l, _) => Some(l.0),
        _ => None,
    });
    let index: HashMap<u64, usize> = labels.enumerate().map(|(n, l)| (l, n)).collect();

    let (mut successors, mut predecessors) = (vec![Vec::new(); index.len()], vec![Vec::new(); index.len()]);
    let mut block = 0;
    for inst in &body.insts {
        if let Inst::Label(l, _) = inst {
            block = index[&l.0];
        }
        inst.for_each_successor(&mut |l| {
            if let Some(&to) = index.get(&l.0) {
                successors[block].push(to);
                predecessors[to].push(block);
            }
        });
    }
    (successors, predecessors)
}

/// The blocks in the order a depth-first search over `successors` leaves them.
fn finished(successors: &[Vec<usize>]) -> Vec<usize> {
    let (mut seen, mut order) = (vec![false; successors.len()], Vec::new());
    for start in 0..successors.len() {
        let mut path = match std::mem::replace(&mut seen[start], true) {
            true => continue,
            false => vec![(start, successors[start].iter())],
        };
        while let Some((block, rest)) = path.last_mut() {
            match rest.next() {
                Some(&to) if !seen[to] => {
                    seen[to] = true;
                    path.push((to, successors[to].iter()));
                }
                Some(_) => {}
                None => {
                    order.push(*block);
                    path.pop();
                }
            }
        }
    }
    order
}
