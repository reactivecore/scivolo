//! Conditionals whose sides only choose a value.

use super::graph::Graph;
use crate::optimize::for_each_local;
use nir::{Bin, Body, Inst, Local, Next, Op, Param, Pool, Type};
use rustc_hash::{FxHashMap, FxHashSet};

/// Operations, inner conditionals and jumps between blocks with parameters both sides of a
/// conditional may have at most for it to become a choice between values.
const MAX_SPECULATED: usize = 4;

/// The blocks of a body that only compute values, without an effect.
pub struct Arms {
    /// The blocks without parameters only one branch leads to, each with its instructions after the
    /// label, the last of which is a jump or a conditional.
    arms: FxHashMap<u64, Vec<Inst>>,
    /// The blocks that only jump on, with the parameters they alone read, and their jumps.
    passing: FxHashMap<u64, (Vec<Param>, Next)>,
}

impl Arms {
    pub fn new(pool: &Pool, body: &Body, graph: &Graph) -> Self {
        let mut arms = FxHashMap::default();
        let mut open: Option<(u64, Vec<Inst>)> = None;
        for inst in &body.insts {
            if let Inst::Label(l, params) = inst {
                let alone = params.is_empty() && graph.entries[graph.blocks[&l.0] as usize] == 1;
                open = alone.then(|| (l.0, Vec::new()));
                continue;
            }
            let Some((label, mut insts)) = open.take() else { continue };
            match inst {
                Inst::Let { op, .. } if cannot_fail(op) && insts.len() < MAX_SPECULATED => {
                    insts.push(inst.clone());
                    open = Some((label, insts));
                }
                Inst::Jump(_) | Inst::If(..) => {
                    insts.push(inst.clone());
                    arms.insert(label, insts);
                }
                _ => {}
            }
        }
        Arms { arms, passing: passing(pool, body) }
    }

    /// The instructions of block `l` if it is such a block.
    pub fn get(&self, l: Local) -> Option<&[Inst]> {
        self.arms.get(&l.0).map(|insts| &insts[..])
    }

    /// The parameters and the jump of block `l` if it only passes them on.
    pub fn passing(&self, l: Local) -> Option<&(Vec<Param>, Next)> {
        self.passing.get(&l.0)
    }

    /// Finds the block at which both sides of a conditional, `then` and `els`, go on with values for
    /// its parameters, having done little before.
    pub fn meeting(&self, then: &Next, els: &Next) -> Option<Local> {
        let mut left = MAX_SPECULATED;
        self.common(then, els, &mut left)
    }

    fn common(&self, then: &Next, els: &Next, left: &mut usize) -> Option<Local> {
        let to = self.end(then, left)?;
        (self.end(els, left)? == to).then_some(to)
    }

    /// The block control reaches by `next` through blocks that only compute; `left` is how many
    /// operations and jumps these may still do.
    fn end(&self, next: &Next, left: &mut usize) -> Option<Local> {
        let Next::Label(l, _) = next else { return None };
        let Some(insts) = self.get(*l) else {
            let Some((_, to)) = self.passing(*l) else { return Some(*l) };
            *left = left.checked_sub(1)?;
            return self.end(to, left);
        };
        let inner = matches!(insts.last(), Some(Inst::If(..)));
        *left = left.checked_sub(insts.len() - 1 + usize::from(inner))?;
        match insts.last()? {
            Inst::Jump(to) => self.end(to, left),
            Inst::If(_, then, els) => self.common(then, els, left),
            _ => None,
        }
    }
}

/// Finds the blocks of `body` with parameters that only jump on and whose parameters nothing else
/// reads.
fn passing(pool: &Pool, body: &Body) -> FxHashMap<u64, (Vec<Param>, Next)> {
    let mut found = FxHashMap::default();
    let mut read_elsewhere = FxHashSet::default();
    let mut before = None;
    for inst in &body.insts {
        let own: &[Param] = match (before.take(), inst) {
            (Some((l, params)), Inst::Jump(to @ Next::Label(..))) => {
                let params: &Vec<Param> = params;
                found.insert(l, (params.clone(), to.clone()));
                params
            }
            _ => &[],
        };
        inst.for_each_operand(&mut |v| {
            for_each_local(pool, v, &mut |l| {
                if !own.iter().any(|p| p.id.0 == l) {
                    read_elsewhere.insert(l);
                }
            });
        });
        if let Inst::Label(l, params) = inst
            && !params.is_empty()
        {
            before = Some((l.0, params));
        }
    }
    let passed =
        |p: &Param| !read_elsewhere.contains(&p.id.0) && !matches!(pool.ty(p.ty), Type::StructValue(_));
    found.retain(|_, (params, _)| params.iter().all(passed));
    found
}

/// Whether `op` computes a value from numbers or addresses, always.
fn cannot_fail(op: &Op) -> bool {
    use Bin::{Fdiv, Frem, Sdiv, Srem, Udiv, Urem};
    match op {
        Op::Bin { bin, .. } => !matches!(bin, Sdiv | Udiv | Srem | Urem | Fdiv | Frem),
        Op::Comp { .. } | Op::Conv { .. } => true,
        _ => false,
    }
}
