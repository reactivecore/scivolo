//! The macro VM, started on the first macro call.

mod later_runs;
mod replaced;
mod wanting;

pub use replaced::EarlierTasty;

use classfile::SharedJdk;
use lower::{Compiled, MacroCalls, SourcedMacros, TastyFiles, TastyNir};
use macros::{Macros, Settings, VmMacros};
use std::collections::HashSet;
use std::path::PathBuf;
use syntax::source::SourceFile;
use tasty::Universe;
use typer::inlining::{AnnotationCall, Annotations, Expanded, Lent, MacroCall, MacroError, MacroRefusal};
use vm::{Classpath, Vm};

/// The most files lowered at once that run macros, each inside the lowering of the one before:
/// the depth of nested macro runs, as dotty's `-Xmax-inlines` bounds nested inline calls.
const MAX_NESTED_MACRO_FILES: usize = 32;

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
    /// The JDK of the first universe whose call expands, taken with the VM's start: it declares
    /// the JDK classes javalib lacks to the lowering.
    jdk: Option<SharedJdk>,
    /// The lowering of the deferred TASTy files of the `--cp` entries, made with the VM.
    files: Option<TastyFiles>,
    /// The deferred files being lowered, outermost first.
    lowering: Vec<String>,
    earlier: EarlierTasty,
    /// The directory of the outlines of the run's suspended files, if they have any.
    outlines: Option<PathBuf>,
    /// The TASTy files lowered in this run without a class of the run they name, by top-level
    /// name.
    wanting: HashSet<String>,
}

impl LazyVm {
    /// Creates the runner of macro calls, its VM not started.
    pub fn new(
        (macro_cp, library, cp): (Vec<PathBuf>, Vec<PathBuf>, Vec<PathBuf>),
        sources: Vec<SourceFile>,
        settings: Settings,
    ) -> LazyVm {
        LazyVm {
            vm: None,
            macro_cp,
            library,
            cp,
            sources,
            settings,
            jdk: None,
            files: None,
            lowering: Vec::new(),
            earlier: EarlierTasty::default(),
            outlines: None,
            wanting: HashSet::new(),
        }
    }

    /// Runs `expand` with the macro runner, starting the VM first if needed, the lowering reading
    /// the JDK of the universe `u`; runs it again after
    /// each round of lowering the TASTy files the run before deferred (ADR 0149), the modules
    /// whose construction failed in that run constructed again. A supplied file is not deferred
    /// again, so it runs at most once more per deferred file. A run parked in an implicit search
    /// returns first: the round follows once it ends (ADR 0156).
    fn with<T>(
        &mut self,
        u: &mut Universe,
        mut expand: impl FnMut(&mut VmMacros<'_>, &mut Universe) -> Result<T, MacroError>,
    ) -> Result<T, MacroError> {
        if self.vm.is_none() {
            self.jdk = u.shared_jdk();
            let (vm, files) = self.start().map_err(|e| MacroError::Unsupported(MacroRefusal::gap(e)))?;
            (self.vm, self.files) = (Some(vm), Some(files));
        }
        loop {
            let vm = self.vm.as_mut().expect("the macro VM");
            let sources = std::mem::take(&mut self.sources);
            let mut runner = VmMacros { vm, sources, settings: self.settings.clone() };
            let out = expand(&mut runner, u);
            self.sources = runner.sources;
            if let Err(MacroError::Search(_, Some(_))) = out {
                return out;
            }
            let failed = self.vm.as_mut().expect("the macro VM").take_failed_modules();
            if !self.lower_deferred() {
                return self.suspended_if_wanting(u, out);
            }
            self.vm.as_mut().expect("the macro VM").forget_modules(failed);
        }
    }

    /// Lowers the TASTy files the VM's provider defers, their macro calls run by this runner,
    /// and supplies their NIR; skips a file being lowered and those beyond
    /// `MAX_NESTED_MACRO_FILES`. Whether it supplied one.
    fn lower_deferred(&mut self) -> bool {
        let mut supplied = false;
        for file in self.vm.as_ref().expect("the macro VM").world.deferred_missing() {
            if self.lowering.contains(&file) || self.lowering.len() >= MAX_NESTED_MACRO_FILES {
                continue;
            }
            let Some(mut files) = self.files.take() else { break };
            self.lowering.push(file.clone());
            let compiled = files.compile(&file, false, MacroCalls::Run(self));
            let unresolved = std::mem::take(&mut files.unresolved);
            self.lowering.pop();
            self.files = Some(files);
            let lowered = compiled.map(|c| match c {
                Compiled::Files(files) => files.into_iter().map(|f| (f.name, f.bytes)).collect(),
                Compiled::Deferred => unreachable!("a file deferred while its macros run"),
            });
            self.vm.as_mut().expect("the macro VM").world.supply_missing(&file, lowered, unresolved);
            supplied = true;
        }
        supplied
    }

    /// The VM over the `--macro-cp` entries, then the `--cp` entries for their resources, its
    /// missing classes, and those the earlier runs compiled, lowered from the TASTy of the `--cp`
    /// entries against `tasty_library`; and that lowering.
    fn start(&self) -> Result<(Vm, TastyFiles), String> {
        let nir = libs::jars()?;
        let own = [&self.macro_cp[..], &self.cp[..]].concat();
        let classpath = Classpath::with_jars(&own, &nir).map_err(|e| format!("{own:?}: {e}"))?;
        let mut vm = Vm::new(classpath).map_err(|e| format!("the macro VM: {e}"))?;
        vm.world.supersede(&self.earlier.0);
        let library = tasty_library(&self.library)?;
        let declared = self.declared();
        vm.world.set_missing(Box::new(TastyNir::new(&library, &self.cp, declared.clone())));
        Ok((vm, TastyFiles::new(&library, &self.cp, declared)))
    }
}

/// Returns `library` with Scala Native's nativelib, which the lowering to NIR refers to, before
/// the javalib's TASTy.
fn tasty_library(library: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let mut library = library.to_vec();
    let javalib = library.iter().position(|j| j.ends_with(libs::JAVALIB_TASTY_JAR)).unwrap_or(library.len());
    library.insert(javalib, libs::jar("nativelib")?);
    Ok(library)
}

impl Macros for LazyVm {
    fn expand(
        &mut self,
        lent: Lent<'_>,
        call: &MacroCall,
        annotations: &Annotations,
    ) -> Result<Expanded, MacroError> {
        let (u, tpd, names, fresh) = lent;
        self.with(u, |runner, u| runner.expand((u, &mut *tpd, &mut *names, &mut *fresh), call, annotations))
    }

    fn expand_annotation(
        &mut self,
        lent: Lent<'_>,
        call: &AnnotationCall,
        annotations: &Annotations,
    ) -> Result<Expanded, MacroError> {
        let (u, tpd, names, fresh) = lent;
        self.with(u, |runner, u| {
            runner.expand_annotation((u, &mut *tpd, &mut *names, &mut *fresh), call, annotations)
        })
    }
}

impl SourcedMacros for LazyVm {
    fn swap_sources(&mut self, sources: Vec<SourceFile>) -> Vec<SourceFile> {
        std::mem::replace(&mut self.sources, sources)
    }
}
