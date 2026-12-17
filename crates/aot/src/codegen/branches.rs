//! Jumps and conditional branches: `if` and `switch`.

use super::body::FnBuilder;
use crate::R;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{Block, BlockArg, InstBuilder};
use nir::{Next, ValId};

impl FnBuilder<'_, '_> {
    /// The block of label `next` and its arguments; polls for the collector before a jump
    /// backward.
    pub fn target(&mut self, next: &Next) -> R<(Block, Vec<BlockArg>)> {
        let Next::Label(l, args) = next else { return Err(format!("jump to {next:?}")) };
        if self.begun.contains(&l.0) {
            self.poll()?;
        }
        let block = *self.blocks.get(&l.0).ok_or("unknown label")?;
        let types = self.param_types.get(&l.0).cloned().unwrap_or_default();
        let mut out = Vec::with_capacity(args.len());
        for (&a, ty) in args.iter().zip(types) {
            out.extend(self.flat_arg(a, ty)?.into_iter().map(BlockArg::from));
        }
        Ok((block, out))
    }

    /// Jumps to label `next`.
    pub fn jump(&mut self, next: &Next) -> R<()> {
        let (block, args) = self.target(next)?;
        self.b.ins().jump(block, &args);
        Ok(())
    }

    /// `if c then … else …`; when both go to one block, the else side passes through a block of
    /// its own.
    pub fn branch(&mut self, c: ValId, then: &Next, els: &Next) -> R<()> {
        let c = self.val(c)?;
        let (then, then_args) = self.target(then)?;
        let (els, els_args) = self.target(els)?;
        if then == els {
            let via = self.b.create_block();
            self.b.ins().brif(c, then, &then_args, via, &[]);
            self.b.switch_to_block(via);
            self.b.ins().jump(els, &els_args);
        } else {
            self.b.ins().brif(c, then, &then_args, els, &els_args);
        }
        Ok(())
    }

    /// `switch scrut`: one comparison per case, then the default.
    pub fn switch(&mut self, scrut: ValId, default: &Next, cases: &[Next]) -> R<()> {
        let s = self.val(scrut)?;
        for case in cases {
            let Next::Case(v, to) = case else { return Err("switch case".into()) };
            let v = self.val(*v)?;
            let eq = self.b.ins().icmp(IntCC::Equal, s, v);
            let (block, args) = self.target(to)?;
            let next = self.b.create_block();
            self.b.ins().brif(eq, block, &args, next, &[]);
            self.b.switch_to_block(next);
        }
        self.jump(default)
    }
}
