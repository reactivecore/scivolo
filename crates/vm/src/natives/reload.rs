//! A new start of the class path's classes, as a new class loader over it gives macro runs.

use crate::Vm;
use crate::interp::Func;

impl Vm {
    /// Starts the classes of the class path again, as dotty's new macro class loader of a later
    /// run (`MacroClassLoader.init`) loads them anew under the compiler's loader, which keeps the
    /// library's: the modules of classes neither of the library nor of the VM are constructed
    /// again on their next access, their variables hold their initial values again, and every
    /// method is lowered again, so that no code holds a module constructed before. The objects
    /// made before stay; a thread still running runs the code it holds.
    pub fn reload_class_path(&mut self) {
        let world = &self.world;
        self.modules.retain(|&g, _| world.of_library(g));
        self.quotes.uninitialized.retain(|&g| world.of_library(g));
        self.funcs.globals.retain(|&g, _| world.of_library(world.owner(g)));
        for f in &mut self.funcs.all {
            if let Func::Nir { code, retired, .. } = f {
                (*code, *retired) = (None, None);
            }
        }
    }
}
