//! The optimizer of release builds: rewrites the NIR of each method before its translation, with
//! what a first translation of the whole program found out about it.

mod boxes;
mod candidates;
mod closed_world;
mod conditions;
mod facts;
mod inliner;
mod interface_slots;
mod objects;
mod verify;

pub use facts::Facts;

use crate::R;
use crate::codegen::Linktime;
use crate::mode::Mode;
use crate::reach::Reach;
use boxes::BoxMethod;
use candidates::Candidate;
use closed_world::ClosedWorld;
use interface_slots::InterfaceSlots;
use nir::{Attr, Body, Defn, DefnKind, GlobalId, Inst, Pool, Val, ValId};
use objects::SettledFields;
use rustc_hash::FxHashMap;
use std::collections::BTreeMap;
use std::rc::Rc;
use vm::World;

/// Methods optimized within each other at most, each a callee of the one before; a callee beyond
/// is not inlined there.
const MAX_NESTED: usize = 64;
/// Times a method is optimized again after loads of its own objects' fields were replaced.
const MAX_ROUNDS: usize = 4;

/// Optimizes the methods of one program: calls with a single target become direct, and small
/// methods, constructors and methods that take closures are inlined, callees first.
pub struct Optimizer {
    closed: ClosedWorld,
    /// The C libraries the `@link`s of the program name, as `Reach::libraries`.
    libraries: BTreeMap<String, String>,
    /// What the code generator may rely on in the second translation, which takes it.
    pub facts: Facts,
    /// The methods that box and unbox.
    boxes: FxHashMap<GlobalId, BoxMethod>,
    settled: SettledFields,
    pub mode: Mode,
    /// The optimized bodies; `None` for a method that stays as it is.
    bodies: FxHashMap<GlobalId, Option<Rc<Body>>>,
    candidates: FxHashMap<GlobalId, Option<Rc<Candidate>>>,
    /// The methods being optimized, each a callee of the one before.
    active: Vec<GlobalId>,
}

/// What the optimizer reads and evaluates definitions with.
pub struct Services<'a> {
    pub world: &'a mut World,
    pub linktime: &'a mut Linktime,
}

impl Optimizer {
    /// Starts with no method optimized but the constructors of modules, for a program whose first
    /// translation reached `reach` and evaluated its link-time conditions with `linktime`.
    pub fn new(reach: Reach, linktime: &mut Linktime, mode: Mode) -> Self {
        let interface_slots = InterfaceSlots::assign(&reach);
        let Reach { world, classes, allocated, incomplete, modules, libraries, funcs, .. } = reach;
        let mut optimizer = Optimizer {
            closed: ClosedWorld::new(classes, &allocated, incomplete),
            libraries,
            facts: Facts::default(),
            boxes: boxes::methods(world),
            settled: SettledFields::find(world, &funcs),
            mode,
            bodies: FxHashMap::default(),
            candidates: FxHashMap::default(),
            active: Vec::new(),
        };
        let services = &mut Services { world, linktime };
        optimizer.facts = Facts {
            interface_slots,
            constant_modules: facts::constant_modules(&mut optimizer, services, &modules),
            early_modules: facts::early_modules(&mut optimizer, services, &modules),
            only_instances: optimizer.closed.only_instances(),
        };
        optimizer
    }

    /// Gives `reach`, the second translation, the C libraries of the first, whose `@link`s may be
    /// on methods inlined everywhere; refuses a program in which it found classes with instances
    /// the first did not.
    pub fn finish(&mut self, reach: &mut Reach) -> R<()> {
        self.closed.check(reach)?;
        reach.libraries.append(&mut self.libraries);
        Ok(())
    }

    /// Optimizes method `g` once; `None` if it stays as it is: it has no body, is `@nooptimize`,
    /// or has a link-time condition the translation refuses.
    pub fn body(&mut self, services: &mut Services, g: GlobalId) -> Option<Rc<Body>> {
        if let Some(known) = self.bodies.get(&g) {
            return known.clone();
        }
        let defn = services.world.defn(g).ok()?;
        let body = decided(services, &defn).map(|body| {
            let body = conditions::forward(&services.world.pool, body);
            check(services.world, g, &body, "the link-time conditions");
            self.active.push(g);
            let mut body = inliner::inline(self, services, (g, body), false);
            check(services.world, g, &body, "inlining");
            let rounds = if is_always_inlined(&defn) { 0 } else { MAX_ROUNDS };
            for _ in 0..rounds {
                let simplified = objects::simplify(services.world, &self.closed, &self.settled, &mut body);
                check(services.world, g, &body, "replacing objects");
                if !simplified || !candidates::may_grow(body.insts.len()) {
                    break;
                }
                body = inliner::inline(self, services, (g, body), true);
                check(services.world, g, &body, "inlining again");
            }
            let body = conditions::forward(&services.world.pool, body);
            check(services.world, g, &body, "forwarding conditions");
            self.active.pop();
            Rc::new(body)
        });
        self.bodies.insert(g, body.clone());
        body
    }

    /// The candidate for inlining method `g`, if it may be inlined and is not being optimized.
    fn candidate(&mut self, services: &mut Services, g: GlobalId) -> Option<Rc<Candidate>> {
        if let Some(known) = self.candidates.get(&g) {
            return known.clone();
        }
        if self.active.contains(&g) || self.active.len() >= MAX_NESTED {
            return None;
        }
        let candidate = self.judge(services, g).map(Rc::new);
        self.candidates.insert(g, candidate.clone());
        candidate
    }

    fn judge(&mut self, services: &mut Services, g: GlobalId) -> Option<Candidate> {
        let defn = services.world.defn(g).ok()?;
        if !candidates::inlinable(services.world, &self.closed, &defn) {
            return None;
        }
        let body = self.body(services, g)?;
        let mut candidate = candidates::candidate(services.world, &self.closed, &defn, body)?;
        candidate.fence &= services.linktime.multithreading;
        Some(candidate)
    }
}

/// Whether the body of `defn` goes into each caller, which optimizes it there, whatever its size.
fn is_always_inlined(defn: &Defn) -> bool {
    defn.attrs.iter().any(|a| matches!(a, Attr::AlwaysInline))
}

/// The body of `defn` with its link-time conditions decided and without the blocks these leave
/// unreachable; `None` if it is not optimized.
fn decided(services: &mut Services, defn: &Defn) -> Option<Body> {
    let DefnKind::Define { body, .. } = &defn.kind else { return None };
    if defn.attrs.iter().any(|a| matches!(a, Attr::NoOpt)) {
        return None;
    }
    let mut insts = Vec::with_capacity(body.insts.len());
    for inst in &body.insts {
        insts.push(match inst {
            Inst::LinktimeIf(cond, then, els) => {
                let taken = services.linktime.decide(services.world, cond).ok()?;
                Inst::Jump(if taken { then } else { els }.clone())
            }
            inst => inst.clone(),
        });
    }
    Some(Body { insts, ..body.clone() }.reachable())
}

/// Stops a debug build of the compiler if `body` of method `g` is wrong after `step`.
fn check(world: &World, g: GlobalId, body: &Body, step: &str) {
    if cfg!(debug_assertions)
        && let Err(e) = verify::verify(&world.pool, body)
    {
        panic!("{} after {step}: {e}", world.name(g));
    }
}

/// Calls `f` with each local value `v` reads, those in the fields of an aggregate too.
pub fn for_each_local(pool: &Pool, v: ValId, f: &mut impl FnMut(u64)) {
    match pool.val(v) {
        Val::Local(l, _) => f(l.0),
        Val::StructValue(vs) | Val::ArrayValue(_, vs) => vs.iter().for_each(|&v| for_each_local(pool, v, f)),
        Val::Const(v) => for_each_local(pool, *v, f),
        _ => {}
    }
}
