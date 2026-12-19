//! The jumps between the blocks of a body.

use super::dominators::Dominators;
use nir::{Body, Inst, Local};
use rustc_hash::FxHashMap;

/// The blocks of one body. Each is two nodes of the dominator tree: handlers are reached from its
/// start, as an instruction in its middle may throw, the blocks its last instruction names from its
/// end.
pub struct Graph {
    pub dominators: Dominators,
    /// The index of each block.
    pub blocks: FxHashMap<u64, u32>,
    /// The jumps to each block, by its index; the call of the function counts for the first.
    pub entries: Vec<u32>,
}

/// The node of the tree at the start of `block`.
pub fn start(block: u32) -> u32 {
    2 * block
}

/// The node of the tree at the end of `block`.
pub fn end(block: u32) -> u32 {
    2 * block + 1
}

impl Graph {
    /// Finds the jumps of `body`; the handler of any instruction counts as reached before the block
    /// has done anything.
    pub fn new(body: &Body) -> Self {
        let labels =
            body.insts.iter().filter_map(|i| if let Inst::Label(l, _) = i { Some(l.0) } else { None });
        let blocks: FxHashMap<u64, u32> = labels.zip(0..).collect();
        let mut successors = vec![Vec::new(); 2 * blocks.len()];
        let mut entries = vec![0; blocks.len()];
        entries[0] = 1;
        let mut block = 0;
        for inst in &body.insts {
            let from = match inst {
                Inst::Label(l, _) => {
                    block = blocks[&l.0];
                    successors[start(block) as usize].push(end(block));
                    continue;
                }
                Inst::Let { .. } | Inst::Throw(..) | Inst::Unreachable(_) => start(block),
                _ => end(block),
            };
            inst.for_each_successor(&mut |l| {
                let to = blocks[&l.0];
                entries[to as usize] += 1;
                successors[from as usize].push(start(to));
            });
        }
        Graph { dominators: Dominators::new(&successors), blocks, entries }
    }

    /// Determines whether control has passed all of block `first` whenever it is in block `then`,
    /// another one.
    pub fn passed(&self, first: Local, then: Local) -> bool {
        self.dominators.dominates(end(self.blocks[&first.0]), start(self.blocks[&then.0]))
    }
}
