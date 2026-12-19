// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   tools/src/main/scala/scala/scalanative/interflow/Inline.scala
//! Which methods are inlined where, as Scala Native's `Inline.shallInline` decides it.

use super::closed_world::ClosedWorld;
use super::for_each_local;
use crate::codegen;
use crate::mode::Mode;
use nir::{Attr, Body, Defn, DefnKind, Inst, Op, Pool, Type};
use rustc_hash::FxHashSet;
use std::rc::Rc;
use vm::World;

/// Instructions of a method that is inlined everywhere (`smallFunctionSize`).
const SMALL: usize = 12;
/// Instructions a callee may have (`maxCalleeSize`).
const MAX_CALLEE: usize = 256;
/// Instructions a caller may grow to (`maxCallerSize`).
const MAX_CALLER: usize = 2048;
/// Calls inlined into each other at most (`maxInlineDepth`).
const MAX_DEPTH: usize = 32;

/// The module whose methods walk the frames of their callers.
const STACK_TRACE: &str = "scala.scalanative.runtime.StackTrace$";
const FILL_IN_STACK_TRACE: &str = "D16fillInStackTrace";

/// A method that may be inlined.
pub struct Candidate {
    pub body: Rc<Body>,
    /// Whether a release fence belongs before each return (`memory_order::publishes`).
    pub fence: bool,
    size: usize,
    always: bool,
    hint: bool,
    constructor: bool,
}

/// A call to inline a candidate at.
pub struct Site {
    /// Whether an argument is an object the caller has just allocated, e.g. a closure.
    pub fresh_args: bool,
    /// The instructions of the caller so far.
    pub caller: usize,
    /// The calls inlined around this one.
    pub depth: usize,
    /// Whether calls were inlined into the caller in an earlier round.
    pub again: bool,
}

/// Determines whether a body of `size` instructions may be optimized in another round.
pub fn may_grow(size: usize) -> bool {
    size <= MAX_CALLER
}

impl Candidate {
    /// Determines whether this method is inlined at `site` in `mode`: always with
    /// `@alwaysinline` in the first round; else within the size limits if it is small, a constructor,
    /// with `@alwaysinline`, with `@inline` (not for size) or takes a fresh object (release-full
    /// only).
    pub fn inlined(&self, mode: Mode, site: &Site) -> bool {
        let small = self.constructor || self.always || self.size <= SMALL;
        let wanted = match mode {
            Mode::Debug => false,
            Mode::ReleaseSize => small,
            Mode::ReleaseFast => small || self.hint,
            Mode::ReleaseFull => small || self.hint || site.fresh_args,
        };
        let fits = self.size <= MAX_CALLEE && site.caller <= MAX_CALLER;
        site.depth < MAX_DEPTH && ((self.always && !site.again) || (wanted && fits))
    }
}

/// Determines whether `defn` keeps its meaning inside another method's frame, and its body is the
/// one the program runs: no `@noinline` or extern method, no method the codegen replaces or
/// evaluates, none that names a class the classpath lacks, which stops the program only when it
/// is called, none that walks the stack or that builds a throwable, whose frames a stack trace
/// leaves out.
pub fn inlinable(world: &mut World, closed: &ClosedWorld, defn: &Defn) -> bool {
    let g = defn.name;
    let kept = |a: &Attr| matches!(a, Attr::NoInline | Attr::NoOpt | Attr::Extern { .. });
    let own = closed.incomplete.contains(&g) || codegen::has_own_translation(world, g);
    if own || defn.attrs.iter().any(kept) {
        return false;
    }
    let sig = world.pool.member_sig(g).unwrap_or("");
    if world.pool.top_name(g) == STACK_TRACE || sig.starts_with(FILL_IN_STACK_TRACE) {
        return false;
    }
    let constructor = sig.starts_with('R');
    let throwable = world.top("java.lang.Throwable");
    let builds_throwable = constructor
        && closed.classes.find(throwable).is_some_and(|throwable| {
            let owner = closed.classes.find(world.owner(g));
            owner.is_some_and(|o| closed.classes.get(o).ancestors.contains(&throwable))
        });
    !builds_throwable
}

/// Makes a candidate of `defn`, which is `inlinable` and whose optimized body is `body`; `None` if
/// the body has frame slots, which a loop around the call would reuse, or returns an aggregate.
pub fn candidate(world: &mut World, closed: &ClosedWorld, defn: &Defn, body: Rc<Body>) -> Option<Candidate> {
    let DefnKind::Define { ty, .. } = defn.kind else { return None };
    let Type::Function(params, ret) = world.pool.ty(ty) else { return None };
    if params.iter().chain([ret]).any(|&t| is_aggregate(&world.pool, t)) || !body.insts.iter().all(movable) {
        return None;
    }
    let has = |f: fn(&Attr) -> bool| defn.attrs.iter().any(f);
    let constructor = world.pool.member_sig(defn.name).is_some_and(|s| s.starts_with('R'));
    Some(Candidate {
        size: size(&world.pool, &body),
        fence: codegen::publishes(world, &closed.classes, defn.name),
        always: has(|a| matches!(a, Attr::AlwaysInline)),
        hint: has(|a| matches!(a, Attr::InlineHint)),
        constructor,
        body,
    })
}

/// The instructions of `body` but labels and the lookups whose result nothing reads, which at most
/// check for null.
fn size(pool: &Pool, body: &Body) -> usize {
    let mut read = FxHashSet::default();
    for inst in &body.insts {
        inst.for_each_operand(&mut |v| for_each_local(pool, v, &mut |l| _ = read.insert(l)));
    }
    let counts = |inst: &&Inst| match inst {
        Inst::Label(..) => false,
        Inst::Let { id, op: Op::Method { .. }, .. } => read.contains(&id.0),
        _ => true,
    };
    body.insts.iter().filter(counts).count()
}

fn is_aggregate(pool: &Pool, ty: nir::TypeId) -> bool {
    matches!(pool.ty(ty), Type::StructValue(_) | Type::ArrayValue(..))
}

/// Whether an instruction keeps its meaning inside another method's frame.
fn movable(inst: &Inst) -> bool {
    !matches!(inst, Inst::Let { op: Op::Stackalloc { .. }, .. } | Inst::LinktimeIf(..))
}
