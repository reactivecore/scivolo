//! The macro VM of a compile whose later runs call macros an earlier run compiled.

use crate::R;
use jvmgen::suspended::{LaterMacros, THIRD_RUN};
use macros::{Macros, VmMacros};
use std::path::{Path, PathBuf};
use typer::inlining::{AnnotationCall, Annotations, Expanded, Lent, MacroCall, MacroError};
use vm::Classpath;

/// Runs macro calls in a VM over the library image, which holds the NIR of `jars`: those of Scala
/// Native and those of the class path.
pub struct MacroVm<'a> {
    pub macros: VmMacros<'a>,
    pub jars: &'a [PathBuf],
    /// Whether an earlier run's directory is on the VM's class path.
    pub later: bool,
}

impl LaterMacros for MacroVm<'_> {
    fn add_earlier(&mut self, dir: &Path) -> Result<(), String> {
        let vm = &mut *self.macros.vm;
        if !std::mem::replace(&mut self.later, true) {
            return vm.add_classpath_first(dir).map_err(|e| format!("{}: {e}", dir.display()));
        }
        vm.world.leave_library(&class_path_tops(self.jars)?);
        vm.world.forget_missed();
        vm.reload_class_path().map_err(|why| format!("{THIRD_RUN} {why}"))
    }
}

/// Lists the top-level names the NIR files of `jars` define and Scala Native's jars do not.
fn class_path_tops(jars: &[PathBuf]) -> R<Vec<String>> {
    let library = libs::jars()?;
    let own: Vec<PathBuf> = jars.iter().filter(|j| !library.contains(j)).cloned().collect();
    if own.is_empty() {
        return Ok(Vec::new());
    }
    let tops = |jars: &[PathBuf]| {
        Classpath::open(jars).map(|mut c| c.tops_ending("")).map_err(|e| format!("{jars:?}: {e}"))
    };
    let library = tops(&library)?;
    Ok(tops(&own)?.into_iter().filter(|top| library.binary_search(top).is_err()).collect())
}

impl Macros for MacroVm<'_> {
    fn expand(
        &mut self,
        lent: Lent<'_>,
        call: &MacroCall,
        annotations: &Annotations,
    ) -> Result<Expanded, MacroError> {
        self.macros.expand(lent, call, annotations)
    }

    fn expand_annotation(
        &mut self,
        lent: Lent<'_>,
        call: &AnnotationCall,
        annotations: &Annotations,
    ) -> Result<Expanded, MacroError> {
        self.macros.expand_annotation(lent, call, annotations)
    }
}
