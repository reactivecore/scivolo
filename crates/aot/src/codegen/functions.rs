//! The reached functions: each translated to Cranelift IR in turn, then a batch of them compiled
//! on worker threads and defined in the object.

use super::flow::Flow;
use super::{Decls, body, external_threads, linktime, memory_order, overflow, replaced, stops, thread_state};
use crate::R;
use crate::mode::Mode;
use crate::optimize::{Optimizer, Services};
use crate::reach::Reach;
use crate::timings::Timings;
use cranelift_codegen::Context;
use cranelift_codegen::control::ControlPlane;
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{FuncId, Module, ModuleReloc};
use cranelift_object::ObjectModule;
use nir::{DefnKind, GlobalId, TypeId};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;
use vm::World;

/// Functions compiled per thread at least; smaller batches use fewer threads.
const PER_THREAD: usize = 16;
/// Translated functions held at most before they are compiled.
pub const BATCH: usize = 1024;

/// The alignment of functions of release builds for speed, in bytes: with that of the instruction set
/// the time of a hot loop varies by a tenth with the code before it.
const ALIGNMENT: u64 = 32;

/// A function translated to Cranelift IR, not compiled yet.
pub struct Translated {
    id: FuncId,
    g: GlobalId,
    alignment: u64,
    ctx: Context,
}

/// Determines whether the codegen translates method `g` or its calls by other means than its body:
/// one it replaces, a `@resolvedAtLinktime` one, the report of a feature executables lack and the
/// accessors of overflow pairs.
pub fn has_own_translation(world: &mut World, g: GlobalId) -> bool {
    replaced::replaced(&world.pool, g).is_some()
        || stops::unsupported_feature(&world.pool, g).is_some()
        || overflow::is_accessor(&world.pool, g)
        || linktime::is_linktime(world, g)
}

/// Determines whether the first parameter of method `g`, of type `first`, is its `this`.
pub fn is_this(world: &World, g: GlobalId, first: TypeId) -> bool {
    let own = matches!(world.pool.ty(first), nir::Type::Ref { name, .. } if *name == world.owner(g));
    own && !world.pool.member_sig(g).is_none_or(nir::demangle::is_static)
}

/// Translates function `g` to Cranelift IR, its body as `optimizer` rewrites it; an extern one,
/// which C may call (e.g. the function of a `CFuncPtr`), behind its C entry, with multithreading
/// in a managed scope if guarded.
pub fn translate(
    module: &mut ObjectModule,
    reach: &mut Reach,
    decls: &mut Decls,
    fb: &mut FunctionBuilderContext,
    (g, optimizer): (GlobalId, Option<&mut Optimizer>),
) -> R<Translated> {
    let defn = reach.world.defn(g).map_err(|e| e.to_string())?;
    let DefnKind::Define { ty, body } = &defn.kind else { unreachable!("reached a non-function") };
    let alignment =
        if optimizer.as_ref().is_some_and(|o| o.mode != Mode::ReleaseSize) { ALIGNMENT } else { 1 };
    let optimized = optimizer
        .and_then(|o| o.body(&mut Services { world: &mut *reach.world, linktime: &mut decls.linktime }, g));
    let mut ctx = Context::new();
    ctx.func.signature = decls.signature(&reach.world.pool, *ty)?;
    let mut id = decls.func(module, reach, g)?;
    if defn.attrs.iter().any(nir::Attr::is_extern) {
        let scope = if decls.polls && external_threads::guarded(&reach.world.pool, g) {
            thread_state::Scope::Managed
        } else {
            thread_state::Scope::Plain
        };
        id = thread_state::behind_c_entry(module, decls, id, scope)?;
    }
    let pool = &reach.world.pool;
    let (ret, this) = match pool.ty(*ty) {
        nir::Type::Function(params, ret) => {
            (Some(*ret), params.first().is_some_and(|&p| is_this(reach.world, g, p)))
        }
        _ => (None, false),
    };
    let release_fence = decls.concurrent && memory_order::publishes(reach.world, &reach.classes, g);
    let mut f = body::FnBuilder::new(FunctionBuilder::new(&mut ctx.func, fb), module, reach, decls);
    f.ret_ty = ret;
    f.has_this = this;
    f.release_fence = release_fence;
    f.func = Some(g);
    f.flow = optimized.as_deref().map(|body| Flow::new(&f.reach.world.pool, body));
    let built = match replaced::replaced(&f.reach.world.pool, g) {
        Some(r) => f.replaced_body(r),
        None => f.body(optimized.as_deref().unwrap_or(body)),
    };
    match built {
        Ok(()) => f.finish(),
        // Temporary until #115 (precise reachability): code reached only through the
        // over-approximated dispatch may name classes the classpath lacks; it stops the program.
        Err(e) if e.starts_with("no definition of") => {
            drop(f);
            reach.incomplete.insert(g);
            let name = reach.world.name(g);
            stops::missing(module, decls, (&mut ctx, fb), &format!("{name}: {e}"))?;
        }
        Err(e) => return Err(format!("{}: {e}", reach.world.name(g))),
    }
    Ok(Translated { id, g, alignment, ctx })
}

/// Compiles the functions of `batch` on at most `threads` threads, then defines them in `module`
/// and records them in the code-address table.
pub fn compile(
    module: &mut ObjectModule,
    reach: &Reach,
    decls: &mut Decls,
    (batch, threads): (&mut Vec<Translated>, usize),
    timings: &mut Timings,
) -> R<()> {
    let clock = Instant::now();
    let isa = module.isa();
    let threads = threads.min(batch.len().div_ceil(PER_THREAD));
    let (todo, next) = (batch.iter_mut().map(Mutex::new).collect::<Vec<_>>(), AtomicUsize::new(0));
    let work = || -> Option<(GlobalId, String)> {
        while let Some(cell) = todo.get(next.fetch_add(1, Ordering::Relaxed)) {
            let mut t = cell.lock().unwrap_or_else(|e| e.into_inner());
            if let Err(e) = t.ctx.compile(isa, &mut ControlPlane::default()) {
                let message = format!("{:?}", e.inner);
                return Some((t.g, message));
            }
        }
        None
    };
    let failed = match threads {
        0 | 1 => work(),
        _ => std::thread::scope(|s| {
            let workers: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
            let results =
                workers.into_iter().map(|w| w.join().unwrap_or_else(|p| std::panic::resume_unwind(p)));
            results.collect::<Vec<_>>().into_iter().flatten().next()
        }),
    };
    drop(todo);
    if let Some((g, e)) = failed {
        return Err(format!("{}: {e}", reach.world.name(g)));
    }
    for t in batch.drain(..) {
        let code = t.ctx.compiled_code().ok_or("a function was not compiled")?;
        let relocs: Vec<ModuleReloc> =
            code.buffer.relocs().iter().map(|r| ModuleReloc::from_mach_reloc(r, &t.ctx.func, t.id)).collect();
        let alignment = t.alignment.max(code.buffer.min_alignment.into());
        module
            .define_function_bytes(t.id, alignment, code.buffer.data(), &relocs)
            .map_err(|e| format!("{}: {e:?}", reach.world.name(t.g)))?;
        decls.frames.record(t.id, t.g, &t.ctx);
    }
    timings.part("reach+codegen", "cranelift", clock.elapsed());
    Ok(())
}
