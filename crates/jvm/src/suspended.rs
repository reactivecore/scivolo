//! Files whose macro calls need an implementation of the same run, compiled after the other files
//! against their classes (dotty's `Driver.finish` with `Run.compileSuspendedUnits`).

use crate::output;
use jvmgen::ClassBytes;
use jvmgen::macro_vm::LazyVm;
use lower::{Isolated, Refusal};
use macros::Macros;
use std::fs::File;
use std::path::{Path, PathBuf};
use syntax::config::Config;
use syntax::source::SourceFile;
use tasty::Universe;
use typer::sbt::Dependencies;
use typer::tpd::TNodeId;

/// Starts the extension of the directory beside the output that holds the classes of the earlier
/// runs; the process id follows it.
const EARLIER_DIR: &str = "earlier";

/// Ends the name of the file beside a directory of earlier runs that its compile locks.
const LOCK: &str = ".lock";

/// The directory beside an output that holds the classes of this process's earlier runs, apart
/// from those of other compiles into the output, and the lock file this process holds while the
/// directory exists; both are removed when dropped.
struct EarlierRuns {
    dir: PathBuf,
    lock_path: PathBuf,
    written: bool,
    lock: Option<File>,
}

impl EarlierRuns {
    fn beside(out: &Path) -> EarlierRuns {
        let dir = out.with_extension(format!("{EARLIER_DIR}-{}", std::process::id()));
        let mut lock_path = dir.clone().into_os_string();
        lock_path.push(LOCK);
        EarlierRuns { dir, lock_path: lock_path.into(), written: false, lock: None }
    }

    /// Replaces the directory's classes by `classes`, written on `threads` threads. The first
    /// call locks the lock file and removes the directories that compiles into the same output,
    /// killed, left behind.
    fn write(&mut self, classes: &[ClassBytes], threads: usize) -> Result<(), String> {
        if !self.written {
            self.written = true;
            remove_abandoned(&self.dir);
            let lock = File::create(&self.lock_path).and_then(|f| f.lock().map(|()| f));
            self.lock = lock.ok();
            if self.lock.is_none() {
                let _ = std::fs::remove_file(&self.lock_path);
            }
        }
        let _ = std::fs::remove_dir_all(&self.dir);
        output::write(&self.dir, &output::entries(classes), (None, threads))
    }
}

impl Drop for EarlierRuns {
    fn drop(&mut self) {
        if self.written {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
        if let Some(_held) = self.lock.take() {
            let _ = std::fs::remove_file(&self.lock_path);
        }
    }
}

/// Removes the directories of earlier runs beside `dir` of other compiles into its output whose
/// lock files nobody holds, and those lock files.
fn remove_abandoned(dir: &Path) {
    let Some(name) = dir.file_name().and_then(|n| n.to_str()) else { return };
    let prefix = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let parent = dir.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let Ok(entries) = std::fs::read_dir(parent) else { return };
    for path in entries.flatten().map(|e| e.path()) {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
        if !(name.starts_with(prefix) && name.ends_with(LOCK)) {
            continue;
        }
        let Ok(file) = File::open(&path) else { continue };
        if file.try_lock().is_ok() {
            let _ = std::fs::remove_dir_all(path.with_extension(""));
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// The JVM backend's generation of a lowered unit's class files, called once per run.
pub type Backend<'a> =
    dyn FnMut(&mut lower::Lower, TNodeId, lower::output::Pickles) -> lower::Result<Vec<ClassBytes>> + 'a;

/// What the runs learn of the sources besides their classes: what Zinc reads, and the SemanticDB
/// occurrences of each file, a later run's after an earlier's.
#[derive(Default)]
pub struct Learned {
    pub dependencies: Dependencies,
    pub semanticdb: Vec<typer::semanticdb::Occurrences>,
}

/// Compiles `sources` as `lower::compile_isolated` does, each attempt in a universe that `open`
/// gives with the class path entries it is handed before the `--cp` entries. While a run
/// suspends files for macro implementations it defines and compiles some other file, the
/// suspended and refused files are compiled again in a new run, the classes of the earlier runs
/// in a directory of this process beside output `out`, emptied first and written on `threads`
/// threads, on the class path of the universe and of the macro VM `runner`; that directory is
/// removed afterwards. The timings of the runs add up, and so does what Zinc learns of them, as
/// dotty's runs tell one callback. A run of a file group (ADR 0158) that suspends starts over
/// with all bodies, as the earlier runs' classes would hold the other groups' left-out bodies.
pub fn compile(
    open: &mut dyn FnMut(&[PathBuf]) -> Universe,
    sources: &[SourceFile],
    (mut config, (backend, generate)): (Config, (lower::Backend, &mut Backend<'_>)),
    runner: &mut LazyVm,
    (out, threads): (&Path, usize),
) -> Result<(Isolated<Vec<ClassBytes>>, Learned), Refusal> {
    let kept_all = || sources.iter().map(|s| lower::copied(s, false)).collect::<Vec<SourceFile>>();
    let mut kept = kept_all();
    let mut done: Isolated<Vec<ClassBytes>> = Isolated::default();
    let mut learned = Learned::default();
    let mut extra = Vec::new();
    let mut earlier = EarlierRuns::beside(out);
    let outcome = loop {
        let mut open_run = || open(&extra);
        let macros = Some(runner as &mut dyn Macros);
        let mut found = Learned::default();
        let mut generate_run = |l: &mut lower::Lower, root, mut pickles: lower::output::Pickles| {
            found.dependencies = std::mem::take(&mut pickles.dependencies);
            found.semanticdb = std::mem::take(&mut pickles.semanticdb);
            generate(l, root, pickles)
        };
        let run = lower::compile_isolated(&mut open_run, &kept, config, macros, (backend, &mut generate_run));
        let run = match run {
            Ok(run) => run,
            Err(mut refusal) => {
                refusal.warnings.items.splice(0..0, std::mem::take(&mut done.diags.items));
                break Err(refusal);
            }
        };
        learned.dependencies.merge(found.dependencies);
        learned.semanticdb.extend(found.semanticdb);
        done.typings += run.typings;
        done.timings.include(&run.timings);
        done.diags.items.extend(run.diags.items);
        let progress = !run.out.is_empty();
        done.out.extend(run.out);
        done.refused = run.refused;
        let suspended = done.refused.iter().any(|r| r.refusal.kind == Some(typer::RefusalKind::Suspended));
        if !suspended || !progress {
            break Ok(());
        }
        if config.file_group.take().is_some() {
            (kept, done, learned) = (kept_all(), Isolated::default(), Learned::default());
            continue;
        }
        let refused: Vec<&str> = done.refused.iter().flat_map(|r| r.file.split(", ")).collect();
        for (k, s) in kept.iter_mut().zip(sources) {
            if !refused.contains(&s.name.as_str()) {
                *k = lower::copied(s, true);
            }
        }
        extra = vec![earlier.dir.clone()];
        if let Err(e) = earlier.write(&done.out, threads).and_then(|()| runner.add_earlier(&earlier.dir)) {
            break Err(Refusal::new(e));
        }
    };
    outcome.map(|()| (done, learned))
}
