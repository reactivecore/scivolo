//! Which blocks control has passed before it reaches a block.

/// The dominator tree of a graph whose node 0 is the entry.
pub struct Dominators {
    /// The numbers of each node when a walk of the tree enters and leaves it; `None` for a node
    /// that cannot be reached.
    spans: Vec<Option<(u32, u32)>>,
}

impl Dominators {
    /// Computes the tree of the nodes whose successors are `successors`, as Cooper, Harvey and
    /// Kennedy's "A Simple, Fast Dominance Algorithm" does.
    pub fn new(successors: &[Vec<u32>]) -> Self {
        let order = reverse_postorder(successors);
        let mut number = vec![u32::MAX; successors.len()];
        for (n, &node) in order.iter().enumerate() {
            number[node as usize] = n as u32;
        }
        let mut predecessors = vec![Vec::new(); order.len()];
        for (n, &node) in order.iter().enumerate() {
            for &to in &successors[node as usize] {
                predecessors[number[to as usize] as usize].push(n as u32);
            }
        }

        let parents = parents(&predecessors);
        let mut children = vec![Vec::new(); order.len()];
        for (n, &parent) in parents.iter().enumerate().skip(1) {
            children[parent as usize].push(n as u32);
        }
        let mut spans = vec![None; successors.len()];
        let (mut clock, mut open) = (0, vec![(0u32, 0usize)]);
        let mut entered = vec![0; order.len()];
        while let Some((n, child)) = open.pop() {
            if child == 0 {
                clock += 1;
                entered[n as usize] = clock;
            }
            match children[n as usize].get(child) {
                Some(&c) => open.extend([(n, child + 1), (c, 0)]),
                None => {
                    clock += 1;
                    spans[order[n as usize] as usize] = Some((entered[n as usize], clock));
                }
            }
        }
        Dominators { spans }
    }

    /// Determines whether every path from the entry to `b` passes `a`.
    pub fn dominates(&self, a: u32, b: u32) -> bool {
        match (self.spans[a as usize], self.spans[b as usize]) {
            (Some((from, to)), Some((at, end))) => from <= at && end <= to,
            _ => false,
        }
    }
}

/// The nodes reachable from node 0, each before its successors except on a way back.
fn reverse_postorder(successors: &[Vec<u32>]) -> Vec<u32> {
    let (mut order, mut seen) = (Vec::new(), vec![false; successors.len()]);
    let mut open = vec![(0u32, 0usize)];
    seen[0] = true;
    while let Some((node, next)) = open.pop() {
        match successors[node as usize].get(next) {
            Some(&to) => {
                open.push((node, next + 1));
                if !std::mem::replace(&mut seen[to as usize], true) {
                    open.push((to, 0));
                }
            }
            None => order.push(node),
        }
    }
    order.reverse();
    order
}

/// The closest dominator of each node, numbered in reverse postorder.
fn parents(predecessors: &[Vec<u32>]) -> Vec<u32> {
    let mut parents = vec![u32::MAX; predecessors.len()];
    parents[0] = 0;
    let mut changed = true;
    while std::mem::take(&mut changed) {
        for n in 1..predecessors.len() {
            let mut parent = u32::MAX;
            for &p in predecessors[n].iter().filter(|&&p| parents[p as usize] != u32::MAX) {
                parent = if parent == u32::MAX { p } else { common(&parents, parent, p) };
            }
            changed |= std::mem::replace(&mut parents[n], parent) != parent;
        }
    }
    parents
}

/// The closest node that dominates both `a` and `b`.
fn common(parents: &[u32], mut a: u32, mut b: u32) -> u32 {
    while a != b {
        if a > b {
            a = parents[a as usize];
        } else {
            b = parents[b as usize];
        }
    }
    a
}

#[cfg(test)]
mod tests {
    use super::Dominators;

    #[test]
    fn a_loop_and_a_merge_have_the_dominators_of_their_paths() {
        // 0 -> 1 (loop header) -> 2 | 3, both -> 4 -> 1 | 5; 6 is not reachable.
        let successors =
            [vec![1], vec![2, 3], vec![4], vec![4], vec![1, 5], vec![], vec![5]].map(|s: Vec<u32>| s);
        let d = Dominators::new(&successors);
        let of = |b| (0..7).filter(|&a| d.dominates(a, b)).collect::<Vec<_>>();
        assert_eq!(of(0), [0]);
        assert_eq!(of(3), [0, 1, 3]);
        assert_eq!(of(4), [0, 1, 4]);
        assert_eq!(of(5), [0, 1, 4, 5]);
        assert_eq!(of(6), [0u32; 0]);
    }
}
