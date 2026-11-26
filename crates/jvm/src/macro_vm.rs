//! The macro VM, started on the first macro call.

use macros::{Macros, Settings, VmMacros};
use std::path::PathBuf;
use syntax::source::SourceFile;
use typer::inlining::{AnnotationCall, Annotations, Expanded, Lent, MacroCall, MacroError};
use vm::{Classpath, Vm};

/// Runs macro calls in a VM over the library's NIR, the `--macro-cp` entries' and the NIR
/// lowered from the TASTy of the `--cp` entries, started when the first call expands.
pub struct LazyVm {
    pub vm: Option<Vm>,
    /// The `--macro-cp` entries.
    pub macro_cp: Vec<PathBuf>,
    /// The library jars the sources are typed against, without Scala Native's.
    pub library: Vec<PathBuf>,
    /// The `--cp` entries.
    pub cp: Vec<PathBuf>,
    pub sources: Vec<SourceFile>,
    pub settings: Settings,
}

impl LazyVm {
    /// Runs `expand` with the macro runner, starting the VM first if needed.
    fn with<T>(
        &mut self,
        expand: impl FnOnce(&mut VmMacros<'_>) -> Result<T, MacroError>,
    ) -> Result<T, MacroError> {
        if self.vm.is_none() {
            self.vm = Some(self.start().map_err(MacroError::Unsupported)?);
        }
        let vm = self.vm.as_mut().expect("the macro VM");
        let sources = std::mem::take(&mut self.sources);
        let mut runner = VmMacros { vm, sources, settings: self.settings.clone() };
        let out = expand(&mut runner);
        self.sources = runner.sources;
        out
    }

    /// The VM over the `--macro-cp` entries, then the `--cp` entries for their resources, its
    /// missing classes lowered from the TASTy of the `--cp` entries against the library with
    /// Scala Native's nativelib, which the lowering to NIR refers to.
    fn start(&self) -> Result<Vm, String> {
        let nir = libs::jars()?;
        let own = [&self.macro_cp[..], &self.cp[..]].concat();
        let classpath = Classpath::with_jars(&own, &nir).map_err(|e| format!("{own:?}: {e}"))?;
        let mut vm = Vm::new(classpath).map_err(|e| format!("the macro VM: {e}"))?;
        let mut library = self.library.clone();
        let javalib =
            library.iter().position(|j| j.ends_with(libs::JAVALIB_TASTY_JAR)).unwrap_or(library.len());
        library.insert(javalib, libs::jar("nativelib")?);
        vm.world.set_missing(Box::new(lower::TastyNir::new(&library, &self.cp)));
        Ok(vm)
    }
}

impl Macros for LazyVm {
    fn expand(
        &mut self,
        lent: Lent<'_>,
        call: &MacroCall,
        annotations: &Annotations,
    ) -> Result<Expanded, MacroError> {
        self.with(|runner| runner.expand(lent, call, annotations))
    }

    fn expand_annotation(
        &mut self,
        lent: Lent<'_>,
        call: &AnnotationCall,
        annotations: &Annotations,
    ) -> Result<Expanded, MacroError> {
        self.with(|runner| runner.expand_annotation(lent, call, annotations))
    }
}
