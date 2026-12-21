//! The macro VM, started on the first macro call.

mod replaced;

pub use replaced::EarlierTasty;

use crate::suspended::THIRD_RUN;
use classfile::SharedJdk;
use lower::{Compiled, Declared, MacroCalls, SourcedMacros, TastyFiles, TastyNir};
use macros::{Macros, Settings, VmMacros};
use std::path::{Path, PathBuf};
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
}

impl LazyVm {
    /// Creates the runner of macro calls, its VM not started.
    pub fn new(
        (macro_cp, library, cp): (Vec<PathBuf>, Vec<PathBuf>, Vec<PathBuf>),
        sources: Vec<SourceFile>,
        settings: Settings,
    ) -> LazyVm {
        let (vm, jdk, files, lowering, earlier) = (None, None, None, Vec::new(), EarlierTasty::default());
        LazyVm { vm, macro_cp, library, cp, sources, settings, jdk, files, lowering, earlier, outlines: None }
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
                return out;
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
            self.lowering.pop();
            self.files = Some(files);
            let lowered = compiled.map(|c| match c {
                Compiled::Files(files) => files.into_iter().map(|f| (f.name, f.bytes)).collect(),
                Compiled::Deferred => unreachable!("a file deferred while its macros run"),
            });
            self.vm.as_mut().expect("the macro VM").world.supply_missing(&file, lowered);
            supplied = true;
        }
        supplied
    }

    /// Puts directory `dir` of an earlier run's classes before the `--cp` entries, also on the
    /// class path of the VM if it has started, which loads the earlier runs' classes from their
    /// TASTy as those of the `--cp` entries. On the second run the VM keeps the classes and
    /// modules it has loaded, as dotty's first suspended run keeps the macro class loader; on a
    /// later one, whose `dir` holds the classes of all runs before, it starts the classes of the
    /// class path again, as dotty runs it with a new macro class loader (`Driver.finish`); refused
    /// where `Vm::reload_class_path` refuses. Of a class of `dir` that the VM has loaded from the
    /// class path in an older version, the one of `dir` takes its place (`EarlierTasty`), also
    /// where a `--macro-cp` or `--cp` entry has NIR of the older one, while
    /// dotty's kept class loader runs the older one on.
    pub fn add_earlier(&mut self, dir: &Path) -> Result<(), String> {
        let later = self.cp.iter().any(|p| p == dir);
        if !later {
            self.cp.insert(0, dir.to_owned());
        }
        self.earlier.add(dir, self.vm.as_mut())?;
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

    /// Makes the TASTy files of directory `dir`, the outlines of the files the last run suspended,
    /// declare their classes to the lowering, which supplies no NIR of them, so that a macro
    /// running code of those classes fails as on dotty's JVM with a `NoClassDefFoundError`; none
    /// for no directory. Takes effect with the next `add_earlier`.
    pub fn set_outlines(&mut self, dir: Option<&Path>) {
        self.outlines = dir.map(Path::to_owned);
    }

    /// What declares the classes macro bodies may name that the library lacks.
    fn declared(&self) -> Declared {
        let outlines = self.outlines.iter().cloned().collect();
        Declared { jdk: self.jdk.clone(), quirks: self.settings.quirks, outlines }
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
