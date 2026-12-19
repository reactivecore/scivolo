//! Conditionals that become a choice between two values, without a jump.

use super::body::FnBuilder;
use crate::R;
use cranelift_codegen::ir::{BlockArg, InstBuilder, Value};
use nir::{Inst, Local, Next, Param, ValId};

/// The values a conditional may choose at most; each is an instruction of its own.
const MAX_CHOSEN: usize = 2;

impl FnBuilder<'_, '_> {
    /// Translates `if c then … else …` in a release build without a branch if both sides only
    /// compute the parameters of one block further on, e.g. `if (a < b) a else b`: computes both and
    /// chooses; returns whether it did.
    pub fn select(&mut self, c: ValId, then: &Next, els: &Next) -> R<bool> {
        let Some(to) = self.flow.as_ref().and_then(|flow| flow.arms.meeting(then, els)) else {
            return Ok(false);
        };
        let types = self.param_types.get(&to.0).ok_or("unknown label")?;
        let few = (1..=MAX_CHOSEN).contains(&types.len());
        if !few || types.iter().any(|&ty| self.is_aggregate(ty)) || self.begun.contains(&to.0) {
            return Ok(false);
        }

        let values: Vec<BlockArg> = self.chosen(to, c, then, els)?.into_iter().map(BlockArg::from).collect();
        self.b.ins().jump(self.blocks[&to.0], &values);
        Ok(true)
    }

    /// The parameters of block `to`, chosen by `c` from those the sides `then` and `els` pass.
    fn chosen(&mut self, to: Local, c: ValId, then: &Next, els: &Next) -> R<Vec<Value>> {
        let c = self.val(c)?;
        let (then, els) = (self.passed(to, then)?, self.passed(to, els)?);
        let pairs = then.into_iter().zip(els);
        Ok(pairs.map(|(t, e)| if t == e { t } else { self.b.ins().select(c, t, e) }).collect())
    }

    /// The parameters of block `to` that control passes when it goes on at `next`, whose blocks are
    /// translated here and not again.
    fn passed(&mut self, to: Local, next: &Next) -> R<Vec<Value>> {
        let Next::Label(l, args) = next else { return Err(format!("jump to {next:?}")) };
        if *l == to {
            let types = self.param_types[&to.0].clone();
            return args.iter().zip(types).map(|(&a, ty)| self.arg_of(a, ty)).collect();
        }
        let arms = &self.flow.as_ref().ok_or("a choice without flow")?.arms;
        if let Some((params, next)) = arms.passing(*l).cloned() {
            return self.passed_on(to, args, &params, &next);
        }
        let Some(insts) = arms.get(*l).map(<[Inst]>::to_vec) else {
            return Err("a choice leaves its blocks".into());
        };
        self.chosen_arms.insert(l.0);
        for inst in &insts {
            match inst {
                Inst::Jump(next) => return self.passed(to, next),
                Inst::If(c, then, els) => return self.chosen(to, *c, then, els),
                inst => _ = self.inst(inst)?,
            }
        }
        Err("a block without terminator".into())
    }

    /// As `passed` for a block that jumps on to `next`, given `args` for its parameters `params`.
    fn passed_on(&mut self, to: Local, args: &[ValId], params: &[Param], next: &Next) -> R<Vec<Value>> {
        let mut before = Vec::with_capacity(params.len());
        for (p, &a) in params.iter().zip(args) {
            let value = self.arg_of(a, p.ty)?;
            before.push((p.id.0, self.vals.insert(p.id.0, value)));
        }
        let values = self.passed(to, next);
        for (l, value) in before {
            match value {
                Some(v) => self.vals.insert(l, v),
                None => self.vals.remove(&l),
            };
        }
        values
    }
}
