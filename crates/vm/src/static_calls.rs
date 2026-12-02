use crate::world::LoadError;
use crate::{Vm, VmError};
use nir::{DefnKind, Global, GlobalId, Inst, Op, Val};
use rustc_hash::FxHashSet;

impl Vm {
    /// Refuses the program in the classpath's directories before it runs if one of its static
    /// calls names a member that no file, native or bridge defines, such as
    /// `Character.getNumericValue`, which the JDK has and javalib lacks: Scala Native's linker
    /// refuses such a program (`ScalaNative.logLinked`). Calls through a virtual method and
    /// errors other than a missing definition stay for the run to meet.
    pub fn check_static_calls(&mut self) -> Result<(), VmError> {
        let mut seen = FxHashSet::default();
        for top in self.world.own_dir_tops() {
            let top = self.world.top(&top);
            for member in self.world.members(top)?.to_vec() {
                for callee in self.static_callees(member)? {
                    if seen.insert(callee) {
                        self.check_callee(callee)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// The members method `member` calls statically; none for another definition.
    fn static_callees(&mut self, member: GlobalId) -> Result<Vec<GlobalId>, VmError> {
        let defn = self.world.defn(member)?;
        let DefnKind::Define { body, .. } = &defn.kind else { return Ok(Vec::new()) };
        let pool = &self.world.pool;
        let callees = body.insts.iter().filter_map(|inst| match inst {
            Inst::Let { op: Op::Call { ptr, .. }, .. } => match *pool.val(*ptr) {
                Val::Global(g, _) if matches!(pool.global(g), Global::Member(..)) => Some(g),
                _ => None,
            },
            _ => None,
        });
        Ok(callees.collect())
    }

    /// Refuses static call target `callee` if it has no definition.
    fn check_callee(&mut self, callee: GlobalId) -> Result<(), VmError> {
        match self.func(callee) {
            Err(VmError::Load(LoadError::Missing(_))) => {
                Err(VmError::Load(LoadError::Missing(self.world.name(callee))))
            }
            _ => Ok(()),
        }
    }
}
