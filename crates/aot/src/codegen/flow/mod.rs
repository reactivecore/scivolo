//! What holds at a point of a function because control has passed another: checks made before are
//! not made again, and modules loaded before are not loaded again.

mod dominators;
mod learn;

use crate::classes::ClassId;
use cranelift_codegen::ir::Value;
use dominators::Dominators;
use nir::{Body, Inst, Local, Next};
use rustc_hash::FxHashMap;

/// A property of the object a local holds.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fact {
    NonNull(u64),
    /// The object is null or an instance of the class.
    Fits(u64, ClassId),
}

/// The facts of one function while its blocks are translated in order. Each block is two nodes of
/// the graph: handlers are reached from its start, as an instruction in its middle may throw, the
/// blocks its last instruction names from its end.
pub struct Flow {
    dominators: Dominators,
    /// The index of each block.
    blocks: FxHashMap<u64, u32>,
    /// The jumps to each block, by its index; the call of the function counts for the first.
    entries: Vec<u32>,
    /// The block being translated.
    current: u32,
    /// The nodes after which each fact holds.
    facts: FxHashMap<Fact, Vec<u32>>,
    modules: FxHashMap<ClassId, Vec<(u32, Value)>>,
    /// What holds if the local with the result of a test is the given one.
    tests: FxHashMap<u64, (Vec<Fact>, bool)>,
    /// The local whose object another one holds too, for the result of a cast or copy.
    originals: FxHashMap<u64, u64>,
}

fn start(block: u32) -> u32 {
    2 * block
}

fn end(block: u32) -> u32 {
    2 * block + 1
}

impl Flow {
    /// Starts at the entry of `body` with nothing known, after finding the jumps between its blocks;
    /// the handler of any instruction counts as reached before the block's facts hold.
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
        Flow {
            dominators: Dominators::new(&successors),
            blocks,
            entries,
            current: 0,
            facts: FxHashMap::default(),
            modules: FxHashMap::default(),
            tests: FxHashMap::default(),
            originals: FxHashMap::default(),
        }
    }

    /// Goes on with the block of label `l`.
    pub fn enter(&mut self, l: Local) {
        self.current = self.blocks[&l.0];
    }

    fn original(&self, l: u64) -> u64 {
        self.originals.get(&l).copied().unwrap_or(l)
    }

    fn of_original(&self, fact: Fact) -> Fact {
        match fact {
            Fact::NonNull(l) => Fact::NonNull(self.original(l)),
            Fact::Fits(l, cls) => Fact::Fits(self.original(l), cls),
        }
    }

    /// Records that local `copy` holds the object of local `of`.
    pub fn same(&mut self, copy: u64, of: u64) {
        self.originals.insert(copy, self.original(of));
    }

    /// Records that `fact` holds from here on.
    pub fn learn(&mut self, fact: Fact) {
        if !self.knows(fact) {
            self.facts.entry(self.of_original(fact)).or_default().push(end(self.current));
        }
    }

    /// Determines whether `fact` holds here.
    pub fn knows(&self, fact: Fact) -> bool {
        let after = self.facts.get(&self.of_original(fact));
        after.is_some_and(|nodes| nodes.iter().any(|&n| self.dominators.dominates(n, end(self.current))))
    }

    /// Records that `facts` hold where local `result` is `when`.
    pub fn test(&mut self, result: u64, facts: &[Fact], when: bool) {
        let facts = facts.iter().map(|&fact| self.of_original(fact)).collect();
        self.tests.insert(result, (facts, when));
    }

    /// Records what a branch on local `condition` says about the blocks `then` and `els`, where
    /// nothing else goes to them.
    pub fn branch(&mut self, condition: u64, then: &Next, els: &Next) {
        let Some((facts, when)) = self.tests.get(&condition) else { return };
        let Next::Label(to, _) = (if *when { then } else { els }) else { return };
        let block = self.blocks[&to.0];
        if self.entries[block as usize] == 1 {
            for &fact in facts {
                self.facts.entry(fact).or_default().push(start(block));
            }
        }
    }

    /// Records that `instance` is module `cls` from here on.
    pub fn loaded(&mut self, cls: ClassId, instance: Value) {
        self.modules.entry(cls).or_default().push((end(self.current), instance));
    }

    /// The instance of module `cls` if it is loaded on every path to here.
    pub fn module(&self, cls: ClassId) -> Option<Value> {
        let loads = self.modules.get(&cls)?;
        let before = |&&(n, _): &&(u32, Value)| self.dominators.dominates(n, end(self.current));
        loads.iter().find(before).map(|&(_, instance)| instance)
    }
}
