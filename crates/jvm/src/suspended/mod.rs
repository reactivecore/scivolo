//! Files whose macro calls need an implementation of the same run, compiled after the other files
//! against their output (dotty's `Driver.finish` with `Run.compileSuspendedUnits`), for every
//! backend.

mod earlier_runs;

use crate::ClassBytes;
use crate::files::class_files;
use crate::macro_vm::LazyVm;
use earlier_runs::EarlierRuns;
use lower::{Isolated, Refusal};
use macros::Macros;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use syntax::config::Config;
use syntax::source::SourceFile;
use tasty::Universe;
use typer::sbt::Dependencies;
use typer::tpd::TNodeId;

/// Says why a third run of suspended files is refused once the macro VM cannot start the class
/// path's classes again (`Vm::reload_class_path`), as dotty's new macro class loader does.
pub const THIRD_RUN: &str = "unsupported: a third run of suspended files, which dotty runs with a new macro \
                             class loader, after";

/// The output of a backend for the files of a run, or of several runs.
pub trait Output: Default {
    /// Determines whether the runs compiled no class.
    fn is_empty(&self) -> bool;

    /// Adds the output of a later run.
    fn include(&mut self, later: Self);

    /// Lists the files, each its path from the output directory and its bytes: a later run reads
    /// the TASTy, its macro runner the TASTy or the NIR.
    fn files(&self) -> Vec<(String, &[u8])>;
}

impl Output for Vec<ClassBytes> {
    fn is_empty(&self) -> bool {
        self.as_slice().is_empty()
    }

    fn include(&mut self, later: Self) {
        self.extend(later);
    }

    fn files(&self) -> Vec<(String, &[u8])> {
        class_files(self)
    }
}

/// A runner of macro calls that can run implementations an earlier run compiled.
pub trait LaterMacros: Macros {
    /// Makes the classes of directory `dir`, the output of all earlier runs, the runner's. The
    /// second run keeps the classes and modules loaded, as dotty's first suspended run keeps the
    /// macro class loader; a later one starts those of the class path again, as dotty runs it with
    /// a new macro class loader (`Driver.finish`), or refuses.
    fn add_earlier(&mut self, dir: &Path) -> Result<(), String>;

    /// Makes the TASTy files of directory `dir`, the outlines of the files the last run suspended,
    /// declare their classes to the runner from the next `add_earlier` on, if it reads TASTy;
    /// none for no directory.
    fn set_outlines(&mut self, _dir: Option<&Path>) {}
}

impl LaterMacros for LazyVm {
    fn add_earlier(&mut self, dir: &Path) -> Result<(), String> {
        LazyVm::add_earlier(self, dir)
    }

    fn set_outlines(&mut self, dir: Option<&Path>) {
        LazyVm::set_outlines(self, dir);
    }
}

/// A backend's generation of a lowered unit's output, called once per run.
pub type Generate<'a, R> =
    dyn FnMut(&mut lower::Lower, TNodeId, lower::output::Pickles) -> lower::Result<R> + 'a;

/// What the runs learn of the sources besides their classes: what Zinc reads, and the SemanticDB
/// occurrences of each file, a later run's after an earlier's.
#[derive(Default)]
pub struct Learned {
    pub dependencies: Dependencies,
    pub semanticdb: Vec<typer::semanticdb::Occurrences>,
}

/// Compiles `sources` as `lower::compile_isolated` does, each attempt in a universe that `open`
/// gives with the class path entries it is handed before the `--cp` entries. While a run
/// suspends files for macro implementations it defines, or for class path macros that name a class
/// of a file it compiles, and compiles some other file or makes the first outline of a file, the
/// suspended and refused files are compiled again in a new run, the output of the earlier runs
/// in a directory of this process beside output `out`, emptied first and written on `threads`
/// threads, on the class path of the universe and of the macro runner `runner`; that directory is
/// removed afterwards. The timings of the runs add up, and so does what Zinc learns of them, as
/// dotty's runs tell one callback. A run of a file group (ADR 0158) that suspends starts over
/// with all bodies: the earlier runs' classes would hold the other groups' left-out bodies, or
/// names its files share with others are numbered in the order of all bodies.
pub fn compile<R: Output>(
    open: &mut dyn FnMut(&[PathBuf]) -> Universe,
    sources: &[SourceFile],
    (mut config, (backend, generate)): (Config, (lower::Backend, &mut Generate<'_, R>)),
    runner: &mut dyn LaterMacros,
    (out, threads): (&Path, usize),
) -> Result<(Isolated<R>, Learned), Refusal> {
    let kept_all = || sources.iter().map(|s| lower::copied(s, false)).collect::<Vec<SourceFile>>();
    let mut kept = kept_all();
    let mut done: Isolated<R> = Isolated::default();
    let mut learned = Learned::default();
    let mut extra = Vec::new();
    let mut earlier = EarlierRuns::beside(out);
    let mut outlined: HashSet<String> = HashSet::new();
    let outcome = loop {
        let mut open_run = || open(&extra);
        let macros = Some(&mut *runner as &mut dyn Macros);
        let (mut found, mut outlines) = (Learned::default(), Vec::new());
        let mut generate_run = |l: &mut lower::Lower, root, mut pickles: lower::output::Pickles| {
            found.dependencies = std::mem::take(&mut pickles.dependencies);
            found.semanticdb = std::mem::take(&mut pickles.semanticdb);
            outlines = outline_files(l, &mut pickles);
            generate(l, root, pickles)
        };
        let run = lower::compile_isolated(&mut open_run, &kept, config, macros, (backend, &mut generate_run));
        let run = match run {
            Ok(run) => run,
            Err(mut refusal) => {
                refusal.warnings.preceded_by(&std::mem::take(&mut done.diags));
                break Err(refusal);
            }
        };
        learned.dependencies.merge(found.dependencies);
        learned.semanticdb.extend(found.semanticdb);
        done.typings += run.typings;
        done.timings.include(&run.timings);
        done.diags.append(run.diags);
        let new_outlines = outlines.iter().filter(|(path, _)| outlined.insert(path.clone())).count();
        let progress = !run.out.is_empty() || new_outlines > 0;
        done.out.include(run.out);
        done.refused = run.refused;
        let suspended = done.refused.iter().any(|r| r.refusal.kind == Some(typer::RefusalKind::Suspended));
        if suspended && let Some(group) = config.file_group.as_mut().filter(|g| !g.all_bodies) {
            group.all_bodies = true;
            (kept, done, learned) = (kept_all(), Isolated::default(), Learned::default());
            outlined.clear();
            continue;
        }
        if !suspended || !progress {
            break only_refusal(&mut done, sources);
        }
        keep_refused(&mut kept, &done, sources);
        extra = vec![earlier.dir.clone()];
        if let Err(e) = hand_over(&mut earlier, &done.out.files(), &outlines, runner, threads) {
            break Err(Refusal::new(e));
        }
    };
    outcome.map(|()| (done, learned))
}

/// Fails with the refusal of the one source of `sources` if `done` compiled nothing of it, with the
/// warnings of the runs.
fn only_refusal<R: Output>(done: &mut Isolated<R>, sources: &[SourceFile]) -> Result<(), Refusal> {
    if sources.len() != 1 || !done.out.is_empty() || done.refused.is_empty() {
        return Ok(());
    }
    let mut refusal = done.refused.swap_remove(0).refusal;
    refusal.warnings.preceded_by(&std::mem::take(&mut done.diags));
    Err(refusal)
}

/// Empties the files of `kept`, copies of `sources`, that `done` did not refuse, for the next run.
fn keep_refused<R>(kept: &mut [SourceFile], done: &Isolated<R>, sources: &[SourceFile]) {
    let refused: Vec<&str> = done.refused.iter().flat_map(|r| r.file.split(", ")).collect();
    for (k, s) in kept.iter_mut().zip(sources) {
        if !refused.contains(&s.name.as_str()) {
            *k = lower::copied(s, true);
        }
    }
}

/// Takes the outlines out of `pickles`, each its path from a class directory and its bytes.
fn outline_files(l: &lower::Lower, pickles: &mut lower::output::Pickles) -> Vec<(String, Vec<u8>)> {
    let outlines = std::mem::take(&mut pickles.outlines).into_iter();
    outlines.map(|p| (format!("{}.tasty", lower::output::tasty_name(l, &p)), p.tasty)).collect()
}

/// Writes the files of the runs so far, `classes`, into `earlier` and the outlines of the last
/// run's suspended files beside it, on `threads` threads, and makes both the runner's.
fn hand_over(
    earlier: &mut EarlierRuns,
    classes: &[(String, &[u8])],
    outlines: &[(String, Vec<u8>)],
    runner: &mut dyn LaterMacros,
    threads: usize,
) -> Result<(), String> {
    earlier.write(classes, threads)?;
    let dir = earlier.write_outlines(outlines, threads)?;
    runner.set_outlines(dir.as_deref());
    runner.add_earlier(&earlier.dir)
}
