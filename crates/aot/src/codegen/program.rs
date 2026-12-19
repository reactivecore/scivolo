//! The translation of everything the program reaches, once to compile it, and before that in
//! release builds once to find out what it reaches.

use super::{
    CLASS, Decls, Options, Root, RttiLayout, carrier_blocks, external_threads, functions, initializers,
    linktime, modules, object_module, start, stubs,
};
use crate::R;
use crate::classes::ObjectHeader;
use crate::optimize::Optimizer;
use crate::reach::Reach;
use crate::timings::Timings;
use cranelift_frontend::FunctionBuilderContext;
use cranelift_module::FuncId;
use cranelift_object::ObjectModule;
use std::time::Instant;
use vm::World;

/// What a translation is for.
pub enum Pass<'a> {
    /// Finds out what the program reaches; nothing is compiled.
    Discover,
    /// Compiles the functions, optimized first in release builds.
    Compile(Option<&'a mut Optimizer>),
}

/// The elements of the array classes, whose instances the runtime also makes from raw memory.
const ARRAYS: [&str; 10] =
    ["Boolean", "Char", "Byte", "Short", "Int", "Long", "Float", "Double", "Object", "Blob"];

/// A program whose functions are all translated.
pub struct Program<'w> {
    pub module: ObjectModule,
    pub reach: Reach<'w>,
    pub decls: Decls,
    /// The static initializers the main function runs.
    pub clinits: Vec<FuncId>,
}

impl<'w> Program<'w> {
    /// Translates the functions reachable from `root` for `pass`.
    pub fn translate(
        world: &'w mut World,
        root: Root,
        options: Options,
        mut pass: Pass,
        timings: &mut Timings,
    ) -> R<Self> {
        let Options { threads, multithreading, .. } = options;
        let mut program = Self::with_roots(world, root, options, timings)?;
        let Program { module, reach, decls, .. } = &mut program;
        if let Pass::Compile(Some(optimizer)) = &mut pass {
            decls.facts = std::mem::take(&mut optimizer.facts);
            if matches!(root, Root::Entry(_)) {
                decls.facts.early_modules.clear();
            }
        }
        // Temporary until #115 (library cache): library functions are compiled again for every
        // program.
        let mut fb = FunctionBuilderContext::new();
        let mut batch = Vec::new();
        loop {
            while let Some(g) = reach.queue.pop() {
                let optimizer = match &mut pass {
                    Pass::Discover => None,
                    Pass::Compile(optimizer) => optimizer.as_deref_mut(),
                };
                let translated = functions::translate(module, reach, decls, &mut fb, (g, optimizer))?;
                if matches!(pass, Pass::Compile(_)) {
                    batch.push(translated);
                }
                if batch.len() >= functions::BATCH {
                    functions::compile(module, reach, decls, (&mut batch, threads), timings)?;
                }
            }
            functions::compile(module, reach, decls, (&mut batch, threads), timings)?;
            let clock = Instant::now();
            for g in reach.dispatch_targets()? {
                decls.func(module, reach, g)?;
            }
            if multithreading {
                carrier_blocks::reach_blocker(module, reach, decls)?;
            }
            timings.part("reach+codegen", "dispatch", clock.elapsed());
            if reach.queue.is_empty() && !reach.undispatched() {
                break;
            }
        }
        if let Pass::Compile(Some(optimizer)) = pass {
            optimizer.finish(reach)?;
        }
        Ok(program)
    }

    /// Reaches what starts with the program: the classes of the runtime, the entry or the main
    /// class with the static initializers, and the hooks C calls.
    fn with_roots(world: &'w mut World, root: Root, options: Options, timings: &mut Timings) -> R<Self> {
        let Options { multithreading, mode, .. } = options;
        let mut module = object_module()?;
        let mut reach = Reach::new(world, ObjectHeader::new(multithreading));
        let rtti = RttiLayout::new(&mut reach)?;
        let mut decls = Decls::new(&mut module, rtti, linktime::Linktime::new(multithreading, mode))?;
        decls.polls = multithreading;
        decls.concurrent = multithreading;
        decls.continuations = multithreading;
        let arrays = ARRAYS.map(|element| format!("scala.scalanative.runtime.{element}Array"));
        for class in [CLASS, "java.lang.String"].into_iter().chain(arrays.iter().map(String::as_str)) {
            let cls = reach.link_top(class)?;
            reach.allocate(cls);
        }
        crate::tables::link_runtime(&mut reach)?;
        let mut clinits = Vec::new();
        match root {
            Root::Entry(entry) => {
                initializers::refuse_own(&mut reach)?;
                decls.stack_checks = false;
                let target = decls.func(&mut module, &mut reach, entry)?;
                stubs::entry_wrapper(&mut module, &mut decls, target)?;
            }
            Root::Main(top) => {
                start::reach_main(&mut module, &mut reach, &mut decls, top)?;
                let clock = Instant::now();
                clinits = initializers::reach_all(&mut module, &mut reach, &mut decls)?;
                timings.part("reach+codegen", "initializers", clock.elapsed());
            }
        }
        if multithreading {
            external_threads::export_hooks(&mut module, &mut reach, &mut decls)?;
            modules::export_init_hooks(&mut module, &mut reach, &mut decls)?;
        }
        Ok(Program { module, reach, decls, clinits })
    }
}
