use crate::{Body, Inst};
use rustc_hash::{FxHashMap, FxHashSet};

impl Body {
    /// Drops the blocks no branch, jump or handler reaches from the entry block.
    pub fn reachable(self) -> Body {
        let starts: Vec<usize> =
            (0..self.insts.len()).filter(|&i| matches!(self.insts[i], Inst::Label(..))).collect();
        let blocks: Vec<(usize, usize)> = starts
            .iter()
            .enumerate()
            .map(|(b, &s)| (s, starts.get(b + 1).copied().unwrap_or(self.insts.len())))
            .collect();
        let index: FxHashMap<u64, usize> = starts
            .iter()
            .enumerate()
            .filter_map(|(b, &s)| match &self.insts[s] {
                Inst::Label(l, _) => Some((l.0, b)),
                _ => None,
            })
            .collect();

        let (mut seen, mut todo) = (FxHashSet::default(), vec![0]);
        while let Some(b) = todo.pop() {
            if seen.insert(b) {
                let (start, end) = blocks[b];
                for inst in &self.insts[start..end] {
                    inst.for_each_successor(&mut |l| todo.extend(index.get(&l.0)));
                }
            }
        }

        let (insts, positions) = blocks
            .iter()
            .enumerate()
            .filter(|(b, _)| seen.contains(b))
            .flat_map(|(_, &(start, end))| start..end)
            .map(|at| (self.insts[at].clone(), self.positions[at]))
            .unzip();
        Body { insts, positions, ..self }
    }
}
