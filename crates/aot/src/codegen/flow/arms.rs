//! Conditionals whose sides only choose a value.

use super::graph::Graph;
use nir::{Bin, Body, Inst, Local, Next, Op};
use rustc_hash::FxHashMap;

/// Operations and inner choices a conditional may do on both of its sides at most to become a
/// choice between values.
const MAX_SPECULATED: usize = 4;

/// The blocks of a body that only one branch leads to and that compute values without an effect,
/// each with its instructions after the label, the last of which is a jump or a conditional.
pub struct Arms(FxHashMap<u64, Vec<Inst>>);

impl Arms {
    pub fn new(body: &Body, graph: &Graph) -> Self {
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
        Arms(arms)
    }

    /// The instructions of block `l` if it is such a block.
    pub fn get(&self, l: Local) -> Option<&[Inst]> {
        self.0.get(&l.0).map(|insts| &insts[..])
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
    /// operations these may still do.
    fn end(&self, next: &Next, left: &mut usize) -> Option<Local> {
        let Next::Label(l, _) = next else { return None };
        let Some(insts) = self.get(*l) else { return Some(*l) };
        let inner = matches!(insts.last(), Some(Inst::If(..)));
        *left = left.checked_sub(insts.len() - 1 + usize::from(inner))?;
        match insts.last()? {
            Inst::Jump(to) => self.end(to, left),
            Inst::If(_, then, els) => self.common(then, els, left),
            _ => None,
        }
    }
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
