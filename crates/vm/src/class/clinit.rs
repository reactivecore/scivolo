//! Static initializers (`<clinit>`): the program's before `main`, the others on linking.

use crate::interp::{Flow, Unwound};
use crate::{Vm, VmError};
use nir::{DefnKind, GlobalId};

/// The signature of a class's static initializer.
pub const CLINIT: &str = "IE";

impl Vm {
    /// Runs the `<clinit>` of class `name`, if it has one.
    pub fn run_static_initializer(&mut self, name: GlobalId) -> Result<(), VmError> {
        let clinit = self.world.member(name, CLINIT);
        if self.world.defn(clinit).is_err() {
            return Ok(());
        }
        match self.call_global(clinit, &[]) {
            Ok(_) => Ok(()),
            Err(u) => match u.into_inner() {
                Unwound::Throw(exc) => Err(VmError::Initializer(exc)),
                Unwound::Fatal(e) => Err(e),
            },
        }
    }

    /// Runs the `<clinit>`s of the classes not linked yet whose files come before the library,
    /// sorted by name, as Scala Native runs every `<clinit>` before `main`; linking them later
    /// runs them no more. A failing `<clinit>` of a class that cannot be loaded, e.g. a
    /// dependency's class extending a trait of a jar not on the classpath, is skipped: a JVM
    /// loads no class nobody uses.
    pub fn run_program_initializers(&mut self) -> Flow<()> {
        let mut clinits = Vec::new();
        for name in self.world.entry_point_tops() {
            let top = self.world.top(&name);
            let clinit = self.world.member(top, CLINIT);
            if !self.classes.by_name.contains_key(&top) && self.world.defn(clinit).is_ok() {
                clinits.push((top, clinit));
                self.classes.eager.insert(top);
            }
        }
        for (top, clinit) in clinits {
            match self.call_global(clinit, &[]) {
                Err(_) if !self.loadable(top) => {
                    self.classes.eager.remove(&top);
                }
                result => {
                    result?;
                }
            }
        }
        Ok(())
    }

    /// Tells whether class `name` and all its ancestors have definitions on the classpath, as a
    /// JVM loads a class only with its supertypes.
    pub fn loadable(&mut self, name: GlobalId) -> bool {
        if self.classes.by_name.contains_key(&name) {
            return true;
        }
        let Ok(defn) = self.world.defn(name) else { return false };
        let (parent, traits) = match &defn.kind {
            DefnKind::Class { parent, traits } | DefnKind::Module { parent, traits } => {
                (*parent, traits.clone())
            }
            DefnKind::Trait { traits } => (None, traits.clone()),
            _ => return true,
        };
        parent.into_iter().chain(traits).all(|a| self.loadable(a))
    }
}
