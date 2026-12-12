//! A new start of the class path's classes, as a new class loader over it gives macro runs.

use crate::interp::Func;
use crate::{CLINIT, Vm};

impl Vm {
    /// Starts the classes of the class path again, as dotty's new macro class loader of a later
    /// run (`MacroClassLoader.init`) loads them anew under the compiler's loader, which keeps the
    /// library's: the modules of classes neither of the library nor of the VM are constructed
    /// again on their next access, their variables hold their initial values again, and every
    /// method is lowered again, so that no code holds a module constructed before. The objects
    /// made before stay; a thread still running runs the code it holds. Refuses, changing
    /// nothing and naming the class, if a class of the class path with a static initializer
    /// (`<clinit>`, e.g. of a companion of `@static` values) has been linked: its initializer
    /// does not run again.
    pub fn reload_class_path(&mut self) -> Result<(), String> {
        let world = &self.world;
        let mut linked: Vec<_> =
            self.classes.by_name.keys().copied().filter(|&c| !world.of_library(c)).collect();
        linked.sort_by_key(|&c| self.world.pool.top_name(c).to_owned());
        for class in linked {
            let clinit = self.world.member(class, CLINIT);
            if self.world.defn(clinit).is_ok() {
                return Err(self.world.pool.top_name(class).to_owned());
            }
        }

        let world = &self.world;
        self.modules.retain(|&g, _| world.of_library(g));
        self.quotes.uninitialized.retain(|&g| world.of_library(g));
        self.funcs.globals.retain(|&g, _| world.of_library(world.owner(g)));
        for f in &mut self.funcs.all {
            if let Func::Nir { code, retired, .. } = f {
                (*code, *retired) = (None, None);
            }
        }
        Ok(())
    }
}
