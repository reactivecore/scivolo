//! Class path macros that name classes of the run, which their class path entry was compiled with
//! and now lacks, as after a build tool deleted the class files of an edited source.

use super::LazyVm;
use tasty::Universe;
use typer::RefusalKind;
use typer::inlining::{MacroError, SUSPENDED};

impl LazyVm {
    /// Returns the outcome `out` of an expansion for `u`, the suspension of the calling file in
    /// place of a gap if a TASTy file lowered so far names a class that no class path entry has
    /// and a source of `u` defines: the outlines of the suspended files declare it to the next run,
    /// which lowers that file again. dotty needs no other run: its macros run from class files,
    /// which name a class without loading it.
    pub fn suspended_if_wanting<T>(
        &mut self,
        u: &mut Universe,
        out: Result<T, MacroError>,
    ) -> Result<T, MacroError> {
        if !matches!(&out, Err(MacroError::Unsupported(r)) if r.kind == RefusalKind::Gap) {
            return out;
        }
        let Some(vm) = &self.vm else { return out };
        let unresolved = vm.world.unresolved_missing().iter();
        let wanting = unresolved.filter(|(_, names)| names.iter().any(|n| u.is_defined_by_source(n)));
        self.wanting.extend(wanting.map(|(file, _)| file.clone()));
        match self.wanting.is_empty() {
            true => out,
            false => Err(MacroError::Unsupported(SUSPENDED.into())),
        }
    }
}
