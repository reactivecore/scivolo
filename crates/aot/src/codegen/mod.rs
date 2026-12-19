//! NIR → Cranelift IR → one object file: the functions reachable from the entry, the module
//! load functions and the class metadata.

mod aggregates;
mod allocation;
mod arrays;
mod blocks;
mod body;
mod branches;
mod c_names;
mod c_unwind;
mod calls;
mod carrier_blocks;
mod checks;
mod constant_modules;
mod consts;
mod decls;
mod dynmethod;
mod elements;
mod external_threads;
mod flow;
mod frames;
mod functions;
mod initializers;
mod insts;
mod intrinsics;
mod linktime;
mod memory;
mod memory_order;
mod methods;
mod modules;
mod objects;
mod ops;
mod overflow;
mod program;
mod replaced;
mod rtti_layout;
mod selects;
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
mod vars;
mod virtual_thread_class;
mod yields;

pub use decls::Decls;
pub use flow::{Dominators, Graph};
pub use functions::{has_own_translation, is_this};
pub use linktime::Linktime;
pub use memory_order::publishes;
pub use rtti_layout::{CLASS, RttiLayout};
pub use stackalloc::slots as stack_slots;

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
use crate::optimize::Optimizer;
use crate::timings::Timings;
use cranelift_codegen::isa;
use cranelift_codegen::settings::{self, Configurable};
use cranelift_module::default_libcall_names;
use cranelift_object::{ObjectBuilder, ObjectModule};
use nir::GlobalId;
use program::{Pass, Program};
use std::collections::BTreeMap;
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
#[derive(Clone, Copy)]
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
    let mut optimizer = match options.mode {
        Mode::Debug => None,
        mode => {
            let mut found = Program::translate(world, root, options, Pass::Discover, timings)?;
            let optimizer = Optimizer::new(found.reach, &mut found.decls.linktime, mode);
            timings.lap("discover");
            Some(optimizer)
        }
    };
    let program = Program::translate(world, root, options, Pass::Compile(optimizer.as_mut()), timings)?;
    let Program { mut module, mut reach, mut decls, clinits } = program;
    if let Root::Main(top) = root {
        let first = [decls.early_loads(&reach), clinits].concat();
        start::define_main(&mut module, &mut reach, &mut decls, top, &first)?;
    }
    timings.lap("reach+codegen");
    reach.count(timings);
    modules::define_loads(&mut module, &mut reach, &mut decls)?;
    if options.multithreading {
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
