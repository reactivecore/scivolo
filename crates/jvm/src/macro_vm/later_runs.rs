//! The classes of earlier runs and the outlines of suspended files, handed to the macro VM before
//! a later run of suspended files.

use super::{LazyVm, tasty_library};
use crate::suspended::THIRD_RUN;
use lower::{Declared, TastyFiles, TastyNir};
use std::path::Path;

impl LazyVm {
    /// Puts directory `dir` of an earlier run's classes before the `--cp` entries, also on the
    /// class path of the VM if it has started, which loads the earlier runs' classes from their
    /// TASTy as those of the `--cp` entries. On the second run the VM keeps the classes and
    /// modules it has loaded, as dotty's first suspended run keeps the macro class loader; on a
    /// later one, whose `dir` holds the classes of all runs before, it starts the classes of the
    /// class path again, as dotty runs it with a new macro class loader (`Driver.finish`); refused
    /// where `Vm::reload_class_path` refuses. Of a class of `dir` that the VM has loaded from the
    /// class path in an older version, the one of `dir` takes its place (`EarlierTasty`), also
    /// where a `--macro-cp` or `--cp` entry has NIR of the older one, while
    /// dotty's kept class loader runs the older one on. The classes of the TASTy files in `wanting`
    /// are lowered again, with the outlines.
    pub fn add_earlier(&mut self, dir: &Path) -> Result<(), String> {
        let later = self.cp.iter().any(|p| p == dir);
        if !later {
            self.cp.insert(0, dir.to_owned());
        }
        self.earlier.add(dir, &std::mem::take(&mut self.wanting), self.vm.as_mut())?;
        let declared = self.declared();
        let Some(vm) = self.vm.as_mut() else { return Ok(()) };
        vm.world.supersede(&self.earlier.0);
        match later {
            true => vm.reload_class_path().map_err(|why| format!("{THIRD_RUN} {why}"))?,
            false => vm.world.add_classpath(dir).map_err(|e| format!("{}: {e}", dir.display()))?,
        }
        let library = tasty_library(&self.library)?;
        vm.world.set_missing(Box::new(TastyNir::new(&library, &self.cp, declared.clone())));
        self.files = Some(TastyFiles::new(&library, &self.cp, declared));
        Ok(())
    }

    /// Sets directory `dir` of the outlines of the files the last run suspended, none for no
    /// directory: from the next `add_earlier` on, the lowering reads their classes' declarations
    /// and supplies no NIR of them.
    pub fn set_outlines(&mut self, dir: Option<&Path>) {
        self.outlines = dir.map(Path::to_owned);
    }

    /// Collects what declares the classes macro bodies may name that the library lacks.
    pub fn declared(&self) -> Declared {
        let outlines = self.outlines.iter().cloned().collect();
        Declared { jdk: self.jdk.clone(), quirks: self.settings.quirks, outlines }
    }
}
