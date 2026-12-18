//! NIR → Cranelift IR → one object file: the functions reachable from the entry, the module
//! load functions and the class metadata.

mod aggregates;
mod arrays;
mod blocks;
mod body;
mod branches;
mod c_names;
mod c_unwind;
mod calls;
mod carrier_blocks;
mod checks;
mod consts;
mod decls;
mod dynmethod;
mod elements;
mod external_threads;
mod frames;
mod functions;
mod initializers;
mod intrinsics;
mod linktime;
mod memory;
mod memory_order;
mod modules;
mod objects;
mod ops;
mod overflow;
mod replaced;
mod rtti_layout;
mod services;
mod signatures;
mod stack_check;
mod stackalloc;
mod start;
mod stops;
mod strings;
mod stubs;
mod thread_state;
mod type_tests;
mod unwind;
mod values;
mod variadic;
mod yields;

pub use decls::Decls;
pub use rtti_layout::{CLASS, RttiLayout};

/// The module of Scala Native's runtime functions the generated code calls.
pub const RUNTIME: &str = "scala.scalanative.runtime.package$";

/// Determines whether exported function C name `name` is a hook the codegen reaches itself where
/// its C runtime calls it: those of module construction, of threads C created and the entry of
/// threads.
pub fn reaches_hook(name: &str) -> bool {
    modules::INIT_HOOKS.contains(&name)
        || external_threads::HOOKS.contains(&name)
        || name == intrinsics::THREAD_ENTRY
}

use crate::R;
use crate::classes::ObjectHeader;
use crate::mode::Mode;
use crate::reach::Reach;
use crate::timings::Timings;
use cranelift_codegen::isa;
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::FunctionBuilderContext;
use cranelift_module::default_libcall_names;
use cranelift_object::{ObjectBuilder, ObjectModule};
use nir::GlobalId;
use std::collections::BTreeMap;
use std::time::Instant;
use vm::World;

fn object_module() -> R<ObjectModule> {
    let mut flags = settings::builder();
    let set = |f: &mut settings::Builder, k, v| f.set(k, v).map_err(|e| e.to_string());
    set(&mut flags, "opt_level", "speed")?;
    set(&mut flags, "is_pic", "true")?;
    set(&mut flags, "preserve_frame_pointers", "true")?;
    set(&mut flags, "enable_pinned_reg", "true")?;
    let isa = isa::lookup(target_lexicon::Triple::host())
        .map_err(|e| e.to_string())?
        .finish(settings::Flags::new(flags))
        .map_err(|e| e.to_string())?;
    let builder =
        ObjectBuilder::new(isa, "scivolo-aot", default_libcall_names()).map_err(|e| e.to_string())?;
    Ok(ObjectModule::new(builder))
}

/// What the executable runs.
pub enum Root {
    /// An `(Int) => Int` method, called by the entry stub, for tests.
    Entry(GlobalId),
    /// The main class, run by `scivolo_aot_main`.
    Main(GlobalId),
}

/// How `compile` works and what it compiles for.
#[derive(Clone, Copy)]
pub struct Options {
    /// The number of threads functions are compiled on at most.
    pub threads: usize,
    /// Whether the executable runs on the multithreaded C runtime, with a lock word in each object.
    pub multithreading: bool,
    /// The build mode, which the link-time values `debugMode` and `releaseMode` follow.
    pub mode: Mode,
}

/// A compiled program, to link.
pub struct Compiled {
    pub object: Vec<u8>,
    /// The header of its objects, which the C runtime it is linked with must have.
    pub header: ObjectHeader,
    /// The C source of the variadic call shims the object calls.
    pub shims: String,
    /// The C libraries its `@link`s name, each with the class or object asking for it.
    pub libraries: BTreeMap<String, String>,
}

/// Compiles the program of `root` into the object file, the variadic call shims it calls and the
/// names of its C libraries.
pub fn compile(world: &mut World, root: Root, options: Options, timings: &mut Timings) -> R<Compiled> {
    let Options { threads, multithreading, mode } = options;
    let mut module = object_module()?;
    let mut reach = Reach::new(world, ObjectHeader::new(multithreading));
    let rtti = RttiLayout::new(&mut reach)?;
    let mut decls = Decls::new(&mut module, rtti, linktime::Linktime::new(multithreading, mode))?;
    decls.polls = multithreading;
    decls.concurrent = multithreading;
    decls.continuations = multithreading;
    for class in [CLASS, "java.lang.String", "scala.scalanative.runtime.CharArray"] {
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
    // Temporary until #115 (library cache): library functions are compiled again for every
    // program.
    let mut fb = FunctionBuilderContext::new();
    let mut batch = Vec::new();
    loop {
        while let Some(g) = reach.queue.pop() {
            batch.push(functions::translate(&mut module, &mut reach, &mut decls, &mut fb, g)?);
            if batch.len() >= functions::BATCH {
                functions::compile(&mut module, &reach, &mut decls, (&mut batch, threads), timings)?;
            }
        }
        functions::compile(&mut module, &reach, &mut decls, (&mut batch, threads), timings)?;
        let clock = Instant::now();
        for g in reach.dispatch_targets()? {
            decls.func(&mut module, &mut reach, g)?;
        }
        if multithreading {
            carrier_blocks::reach_blocker(&mut module, &mut reach, &mut decls)?;
        }
        timings.part("reach+codegen", "dispatch", clock.elapsed());
        if reach.queue.is_empty() && !reach.undispatched() {
            break;
        }
    }
    if let Root::Main(top) = root {
        start::define_main(&mut module, &mut reach, &mut decls, top, &clinits)?;
    }
    timings.lap("reach+codegen");
    reach.count(timings);
    modules::define_loads(&mut module, &mut reach, &mut decls)?;
    if multithreading {
        carrier_blocks::define(&mut module, &mut reach, &mut decls)?;
    }
    crate::tables::define(&mut module, &mut reach, &mut decls)?;
    std::mem::take(&mut decls.frames).define(&mut module, &mut reach, &mut decls)?;
    crate::resources::define(&mut module, reach.world)?;
    decls.define_roots(&mut module)?;
    let shims = format!("#include <stdint.h>\n{}", decls.shims.concat());
    timings.lap("tables");
    let object = module.finish().emit().map_err(|e| e.to_string())?;
    timings.lap("emit");
    Ok(Compiled { object, header: reach.classes.header, shims, libraries: reach.libraries })
}
