//! Blocks, values and control flow of one function body.

use super::Decls;
use super::flow::Flow;
use super::stackalloc;
use crate::R;
use crate::reach::Reach;
use cranelift_codegen::ir::{Block, SourceLoc, Value, types};
use cranelift_frontend::{FunctionBuilder, Variable};
use cranelift_module::{FuncId, Module};
use cranelift_object::ObjectModule;
use nir::{Body, Inst, Local, Next, Param, TypeId};
use std::collections::{HashMap, HashSet};

pub struct FnBuilder<'a, 'w> {
    pub b: FunctionBuilder<'a>,
    pub module: &'a mut ObjectModule,
    pub reach: &'a mut Reach<'w>,
    pub decls: &'a mut Decls,
    /// The block of each label.
    pub blocks: HashMap<u64, Block>,
    pub vals: HashMap<u64, Value>,
    /// Locals holding a statically resolved method.
    pub methods: HashMap<u64, FuncId>,
    /// The block returning to the caller with an exception pending.
    pub propagate: Option<Block>,
    /// The type of each `var`.
    pub var_types: HashMap<u64, nir::TypeId>,
    /// The variable of each `var` kept in a register.
    pub vars: HashMap<u64, Variable>,
    /// The unwind edge of the instruction being translated.
    pub unwind: Next,
    /// Locals holding a `@resolvedAtLinktime` method, whose calls are its value.
    pub linktime_methods: HashMap<u64, nir::GlobalId>,
    /// The fields of locals holding an aggregate value.
    pub pairs: HashMap<u64, Vec<Value>>,
    /// The shared block of each runtime throw without a handler.
    pub fail_blocks: HashMap<&'static str, Block>,
    /// Locals known not to be null: fresh objects.
    pub non_null: HashSet<u64>,
    /// The NIR types of each block's parameters.
    pub param_types: HashMap<u64, Vec<nir::TypeId>>,
    /// The NIR result type of the function.
    pub ret_ty: Option<nir::TypeId>,
    /// Whether the first parameter is `this`, which is never null.
    pub has_this: bool,
    /// The sizes of the `stackalloc`s that are slots of the frame.
    pub stackalloc_slots: HashMap<u64, u32>,
    /// The labels whose blocks were begun: a jump to one goes backward.
    pub begun: HashSet<u64>,
    /// Whether a fence precedes each return: of a constructor publishing final fields safely,
    /// with multithreading.
    pub release_fence: bool,
    /// The function being translated.
    pub func: Option<nir::GlobalId>,
    /// How often instructions read each local.
    pub reads: HashMap<u64, u32>,
    /// The labels whose blocks were translated as one side of a choice.
    pub chosen_arms: HashSet<u64>,
    /// What earlier blocks have checked and loaded, in a release build.
    pub flow: Option<Flow>,
}

impl<'a, 'w> FnBuilder<'a, 'w> {
    pub fn new(
        b: FunctionBuilder<'a>,
        module: &'a mut ObjectModule,
        reach: &'a mut Reach<'w>,
        decls: &'a mut Decls,
    ) -> Self {
        Self {
            b,
            module,
            reach,
            decls,
            blocks: HashMap::new(),
            vals: HashMap::new(),
            methods: HashMap::new(),
            propagate: None,
            var_types: HashMap::new(),
            vars: HashMap::new(),
            unwind: Next::None,
            linktime_methods: HashMap::new(),
            pairs: HashMap::new(),
            fail_blocks: HashMap::new(),
            non_null: Default::default(),
            param_types: HashMap::new(),
            ret_ty: None,
            has_this: false,
            stackalloc_slots: HashMap::new(),
            chosen_arms: HashSet::new(),
            begun: HashSet::new(),
            release_fence: false,
            func: None,
            reads: HashMap::new(),
            flow: None,
        }
    }

    pub fn body(&mut self, body: &Body) -> R<()> {
        for (n, inst) in body.insts.iter().enumerate() {
            let Inst::Label(l, params) = inst else { continue };
            let block = self.b.create_block();
            if n == 0 {
                self.b.append_block_params_for_function_params(block);
                if let Some(this) = params.first().filter(|_| self.has_this) {
                    self.non_null.insert(this.id.0);
                }
            } else {
                for p in params {
                    for param in self.decls.abi_params(&self.reach.world.pool, p.ty)? {
                        self.b.append_block_param(block, param.value_type);
                    }
                }
            }
            self.blocks.insert(l.0, block);
            self.param_types.insert(l.0, params.iter().map(|p| p.ty).collect());
        }
        self.record_reads(body);
        self.stackalloc_slots = stackalloc::slots(&self.reach.world.pool, body);
        let reachable = super::blocks::reachable(self.reach.world, &mut self.decls.linktime, body)?;
        let calls = super::stack_check::calls(&self.reach.world.pool, &self.decls.facts, body);
        let (mut open, mut check, mut entry) = (false, self.decls.stack_checks && calls, calls);
        for (n, inst) in body.insts.iter().enumerate() {
            let pos = body.positions.get(n).map_or(SourceLoc::default(), |p| SourceLoc::new(p.0));
            self.b.set_srcloc(pos);
            if let Inst::Label(l, params) = inst {
                if !reachable.contains(&l.0) || self.chosen_arms.contains(&l.0) {
                    open = false;
                    continue;
                }
                self.begin(*l, params);
                if std::mem::take(&mut check) {
                    let first =
                        body.positions.get(n + 1).map_or(SourceLoc::default(), |p| SourceLoc::new(p.0));
                    self.b.set_srcloc(first);
                    self.stack_check()?;
                }
                if std::mem::take(&mut entry) {
                    self.poll()?;
                }
                open = true;
                continue;
            }
            if open {
                open = !(self.test_and_branch(inst, body.insts.get(n + 1))? || self.inst(inst)?);
            }
        }
        match open {
            true => Err("a block without terminator".into()),
            false => Ok(()),
        }
    }

    /// Goes on with the block of label `l`, whose parameters are `params`.
    fn begin(&mut self, l: Local, params: &[Param]) {
        let block = self.blocks[&l.0];
        self.b.switch_to_block(block);
        self.begun.insert(l.0);
        if let Some(flow) = &mut self.flow {
            flow.enter(l);
        }
        let values = self.b.block_params(block).to_vec();
        self.bind_params(params, &values);
    }

    /// Records the locals the instructions of `body` read.
    fn record_reads(&mut self, body: &Body) {
        for inst in &body.insts {
            inst.for_each_operand(&mut |v| {
                if let nir::Val::Local(l, _) = self.reach.world.pool.val(v) {
                    *self.reads.entry(l.0).or_default() += 1;
                }
            });
        }
    }

    pub fn finish(mut self) {
        self.define_propagate();
        self.b.seal_all_blocks();
        self.b.finalize(self.module.target_config());
    }

    /// The Cranelift type of NIR type `t`.
    pub fn ty(&self, t: TypeId) -> R<types::Type> {
        self.decls.value_type(&self.reach.world.pool, t)
    }
}
