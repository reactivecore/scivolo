//! Files whose macro calls need an implementation of the same run, compiled after the other files
//! against their classes (dotty's `Driver.finish` with `Run.compileSuspendedUnits`).

use crate::output;
use jvmgen::ClassBytes;
use jvmgen::macro_vm::LazyVm;
use lower::{Isolated, Refusal};
use macros::Macros;
use std::path::{Path, PathBuf};
use syntax::config::Config;
use syntax::source::SourceFile;
use tasty::Universe;
use typer::sbt::Dependencies;
use typer::tpd::TNodeId;

/// Starts the extension of the directory beside the output that holds the classes of the earlier
/// runs; the process id follows it.
const EARLIER_DIR: &str = "earlier";

/// Names the directory beside output `out` that holds the classes of this process's earlier runs,
/// apart from those of other compiles into `out`.
pub fn earlier_dir(out: &Path) -> PathBuf {
    out.with_extension(format!("{EARLIER_DIR}-{}", std::process::id()))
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
/// in directory `classes`, emptied first and written on `threads` threads, on the class path of
/// the universe and of the macro VM `runner`; that directory is removed afterwards. The timings
/// of the runs add up, and so does what Zinc learns of them, as dotty's runs tell one callback.
pub fn compile(
    open: &mut dyn FnMut(&[PathBuf]) -> Universe,
    sources: &[SourceFile],
    (config, (backend, generate)): (Config, (lower::Backend, &mut Backend<'_>)),
    runner: &mut LazyVm,
    (classes, threads): (&Path, usize),
) -> Result<(Isolated<Vec<ClassBytes>>, Learned), Refusal> {
    let cp = runner.cp.clone();
    let mut kept: Vec<SourceFile> = sources.iter().map(|s| lower::copied(s, false)).collect();
    let mut done: Isolated<Vec<ClassBytes>> = Isolated {
        out: Vec::new(),
        diags: Default::default(),
        refused: Vec::new(),
        typings: 0,
        timings: Default::default(),
    };
    let mut learned = Learned::default();
    let mut extra = Vec::new();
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
        let suspended = done.refused.iter().any(|r| r.refusal.what.contains(typer::inlining::SUSPENDED));
        if !suspended || !progress {
            break Ok(());
        }
        let refused: Vec<&str> = done.refused.iter().flat_map(|r| r.file.split(", ")).collect();
        for (k, s) in kept.iter_mut().zip(sources) {
            if !refused.contains(&s.name.as_str()) {
                *k = lower::copied(s, true);
            }
        }
        extra = vec![classes.to_path_buf()];
        let _ = std::fs::remove_dir_all(classes);
        if let Err(e) = output::write(classes, &output::entries(&done.out), (None, threads)) {
            break Err(Refusal::new(e));
        }
        runner.cp = [&extra[..], &cp[..]].concat();
        runner.vm = None;
    };
    if !extra.is_empty() {
        let _ = std::fs::remove_dir_all(classes);
    }
    outcome.map(|()| (done, learned))
}
