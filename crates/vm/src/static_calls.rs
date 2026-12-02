//! The check that the static calls `main` reaches in the program's own NIR have definitions.

use crate::world::LoadError;
use crate::{Vm, VmError};
use nir::{DefnKind, Global, GlobalId, Inst, Op, StrId, Val};
use rustc_hash::FxHashSet;

/// The signature of a main class's `main(Array[String]): Unit`.
pub const MAIN_SIG: &str = "D4mainLAL16java.lang.String_uEo";

/// How a constructor's signature starts.
const CONSTRUCTOR: char = 'R';

/// What `check_static_calls` reached so far.
#[derive(Default)]
struct Reached {
    members: FxHashSet<GlobalId>,
    sigs: FxHashSet<StrId>,
    instantiated: FxHashSet<GlobalId>,
    callees: FxHashSet<GlobalId>,
    queue: Vec<GlobalId>,
}

impl Vm {
    /// Refuses the program in the classpath's directories before it runs if a static call that
    /// `main` of `entry` reaches names a member that no file, native or bridge defines, such as
    /// `Character.getNumericValue`, which the JDK has and javalib lacks: Scala Native's linker
    /// refuses a program with a reachable missing definition (`ScalaNative.logLinked`).
    /// Reaches the program's own methods only, through static calls, function references, the
    /// methods of the signatures it calls virtually and the constructors of the classes and
    /// objects it creates; code reached only from the library, and errors other than a missing
    /// definition, stay for the run to meet.
    pub fn check_static_calls(&mut self, entry: &str) -> Result<(), VmError> {
        let own: FxHashSet<GlobalId> = self.world.own_dir_tops().iter().map(|t| self.world.top(t)).collect();
        let main_top = self.world.top(entry);
        if !own.contains(&main_top) {
            return Ok(());
        }
        let mut own_members = Vec::new();
        for &top in &own {
            if let Ok(members) = self.world.members(top) {
                own_members.extend_from_slice(members);
            }
        }

        let mut r = Reached::default();
        r.reach(self.world.member(main_top, MAIN_SIG));
        while let Some(member) = r.queue.pop() {
            for (op_kind, g) in self.uses(member) {
                self.follow(&mut r, (op_kind, g), (&own, &own_members))?;
            }
        }
        Ok(())
    }

    /// Follows use `g` of kind `kind` in reached code: checks a static call's target and
    /// reaches what the use reaches of `own_members`, the members of the `own` tops.
    fn follow(
        &mut self,
        r: &mut Reached,
        (kind, g): (Use, GlobalId),
        (own, own_members): (&FxHashSet<GlobalId>, &[GlobalId]),
    ) -> Result<(), VmError> {
        match kind {
            Use::Call if r.callees.insert(g) => self.check_callee(g)?,
            Use::Method(sig) if r.sigs.insert(sig) => {
                let pool = &self.world.pool;
                let with_sig =
                    own_members.iter().filter(|&&m| member_of(pool, m).is_some_and(|(_, s)| s == sig));
                with_sig.for_each(|&m| r.reach(m));
            }
            Use::Instance if own.contains(&g) && r.instantiated.insert(g) => {
                let pool = &self.world.pool;
                let ctors = own_members.iter().filter(|&&m| {
                    member_of(pool, m).is_some_and(|(o, s)| o == g && pool.str(s).starts_with(CONSTRUCTOR))
                });
                ctors.for_each(|&m| r.reach(m));
            }
            _ => {}
        }
        if let Some((owner, _)) = member_of(&self.world.pool, g)
            && own.contains(&owner)
        {
            r.reach(g);
        }
        Ok(())
    }

    /// The globals method `member` uses, by how, in the branches its link-time conditions take;
    /// none for another definition, one that does not load, or one whose condition needs an
    /// accessor method.
    fn uses(&mut self, member: GlobalId) -> Vec<(Use, GlobalId)> {
        let Ok(defn) = self.world.defn(member) else { return Vec::new() };
        let Some(defn) = self.fold_linktime(defn) else { return Vec::new() };
        let DefnKind::Define { body, .. } = &defn.kind else { return Vec::new() };
        let pool = &self.world.pool;
        let mut uses = Vec::new();
        for inst in &body.insts {
            if let Inst::Let { op, .. } = inst {
                match op {
                    Op::Call { ptr, .. } if let Val::Global(g, _) = *pool.val(*ptr) => {
                        uses.push((Use::Call, g))
                    }
                    Op::Method { sig, .. } => uses.push((Use::Method(*sig), member)),
                    Op::Module(t) | Op::Classalloc { name: t, .. } => uses.push((Use::Instance, *t)),
                    _ => {}
                }
            }
            inst.for_each_operand(&mut |v| {
                if let Val::Global(g, _) = *pool.val(v)
                    && matches!(pool.global(g), Global::Member(..))
                {
                    uses.push((Use::Reference, g));
                }
            });
        }
        uses
    }

    /// Refuses static call target `callee` if neither a file nor a native defines it, without
    /// linking its class.
    fn check_callee(&mut self, callee: GlobalId) -> Result<(), VmError> {
        let missing = matches!(self.world.defn(callee), Err(LoadError::Missing(_)));
        match missing && self.native(callee).is_none() {
            true => Err(VmError::Load(LoadError::Missing(self.world.name(callee)))),
            false => Ok(()),
        }
    }
}

/// How reached code uses a global.
#[derive(Clone, Copy)]
enum Use {
    /// The target of a static call.
    Call,
    /// A virtual call of the signature; the global is the calling method.
    Method(StrId),
    /// The class allocated or the object loaded.
    Instance,
    /// Any other reference to a member, such as a function pointer.
    Reference,
}

impl Reached {
    /// Queues `member` unless it was reached before.
    fn reach(&mut self, member: GlobalId) {
        if self.members.insert(member) {
            self.queue.push(member);
        }
    }
}

/// The owner and signature of member `g`; `None` for a top-level name.
fn member_of(pool: &nir::Pool, g: GlobalId) -> Option<(GlobalId, StrId)> {
    match *pool.global(g) {
        Global::Member(owner, sig) => Some((owner, sig)),
        _ => None,
    }
}
