//! A unit of several source files whose refused files are left out, and with them the files that
//! need them.

use crate::Refusal;
use crate::attributed::Attributed;
use crate::units::compile_attributed;
use syntax::config::Config;
use syntax::diag::{Diagnostic, Diagnostics};
use syntax::source::{SourceFile, Sources};
use tasty::Universe;
use typer::inlining::Macros;
use typer::timings::{Stage, Started, Timings};
use typer::tpd::TNodeId;
use typer::{MetUniques, RefusalKind};

/// What `compile_attributed` makes of a unit: the output and warnings of the files it compiles,
/// the refusals of the files it left out, suspended for macros of the run they call, and the
/// `$N$` names it met.
pub struct Attempt<R> {
    pub out: R,
    pub diags: Diagnostics,
    pub suspended: Vec<Attributed>,
    pub met_uniques: MetUniques,
}

/// The output of the files a unit accepts, its warnings, the refusals of the others, the
/// number of times the unit was typed, the time of its stages over all typings and the `$N$` names
/// it met.
#[derive(Default)]
pub struct Isolated<R> {
    pub out: R,
    pub diags: Diagnostics,
    pub refused: Vec<FileRefusal>,
    pub typings: usize,
    pub timings: Timings,
    pub met_uniques: MetUniques,
}

/// A source file left out of a unit, why, and the typing that refused it, counted from 1.
pub struct FileRefusal {
    pub file: String,
    pub refusal: Refusal,
    pub typing: usize,
}

/// The NIR files of `compile_isolated`.
pub fn compile_sources_isolated(
    open: &mut dyn FnMut() -> Universe,
    files: &[SourceFile],
    cfg: Config,
    macros: Option<&mut dyn Macros>,
) -> Result<Isolated<Vec<crate::NirFile>>, Refusal> {
    let generate = |l: &mut crate::Lower, root, _| crate::codegen::unit(l, root);
    let unit = (cfg, &MetUniques::default());
    compile_isolated(open, files, unit, macros, (crate::Backend::Native, generate))
}

/// Compiles `files`, of which an earlier run met the `$N$` names `met`, as `compile_units` does,
/// each attempt in a universe from `open`; the refusals of an attempt that lie in some files leave
/// them out, blanked so that the others keep their offsets, and the rest is compiled again, so that
/// a file needing a refused one is refused in turn. An attempt whose only refusals suspend some files for macros of the run they
/// call compiles the others without them, not typed again, as dotty's run goes on without its
/// suspended units. Refuses the whole unit where it has one file, or no refusal of an attempt
/// lies in a file not left out already, naming the first file refused before, if any; with
/// `cfg.needs_every_file` also at the first refusal if no file is suspended. Refuses the unit of a
/// file group at the first suspension, as one process compiles all files then. The
/// warnings of the files left out come before those of the outcome, in the unit's warnings or the
/// whole unit's refusal.
pub fn compile_isolated<R>(
    open: &mut dyn FnMut() -> Universe,
    files: &[SourceFile],
    (cfg, met): (Config, &MetUniques),
    mut macros: Option<&mut dyn Macros>,
    (backend, mut generate): (
        crate::Backend,
        impl FnMut(&mut crate::Lower, TNodeId, crate::output::Pickles) -> crate::Result<R>,
    ),
) -> Result<Isolated<R>, Refusal> {
    let mut left = LeftOut {
        files,
        located: Sources::new(files).ok(),
        kept: files.iter().map(|f| with_text(f, f.text.clone())).collect(),
        left_out: vec![false; files.len()],
        refused: Vec::new(),
        warnings: Vec::new(),
    };
    let mut typings = 0;
    let mut timings = Timings::default();
    loop {
        typings += 1;
        let start = Started::now();
        let mut u = open();
        timings.add(Stage::Open, start);
        let generate = (backend, &mut generate);
        let lent = macros.as_deref_mut().map(|m| m as &mut dyn Macros);
        let attempt =
            compile_attributed(&mut u, &left.kept, (cfg, met), (lent, true), generate, &mut timings);
        timings.add_profile(&mut u);
        let mut refusals = match attempt {
            Ok(Attempt { out, mut diags, suspended, met_uniques }) => {
                let unplaced = left.leave_out((suspended, true), typings);
                if unplaced.iter().all(|a| left.covers(&a.files)) {
                    diags.items.splice(0..0, left.warnings);
                    let refused = left.refused;
                    return Ok(Isolated { out, diags, refused, typings, timings, met_uniques });
                }
                unplaced
            }
            Err(refusals) => refusals,
        };
        if cfg.file_group.is_some()
            && let Some(at) = refusals.iter().position(|a| suspends_file(&a.refusal))
        {
            return Err(refusals.swap_remove(at).refusal);
        }
        let before = left.refused.len();
        let whole = cfg.needs_every_file && !left.suspends(&refusals);
        let mut refusals = if whole { refusals } else { left.leave_out((refusals, false), typings) };
        if left.refused.len() == before {
            return Err(left.whole_unit(refusals.swap_remove(0).refusal));
        }
    }
}

/// The files of a unit, those left out blanked in `kept`, why they were left out and their
/// warnings.
struct LeftOut<'a> {
    files: &'a [SourceFile],
    located: Option<Sources<'a>>,
    kept: Vec<SourceFile>,
    left_out: Vec<bool>,
    refused: Vec<FileRefusal>,
    warnings: Vec<Diagnostic>,
}

impl LeftOut<'_> {
    /// Makes `refusal` that of the whole unit: names the first file refused before, if any, and adds
    /// the warnings of the files left out.
    fn whole_unit(self, mut refusal: Refusal) -> Refusal {
        if let Some(first) = self.refused.first() {
            refusal.what = format!("{}, after refusing {}: {}", refusal.what, first.file, first.refusal.what);
        }
        refusal.warnings.items.splice(0..0, self.warnings);
        refusal
    }

    /// Determines whether `files` are some files, all left out.
    fn covers(&self, files: &[usize]) -> bool {
        !files.is_empty() && files.iter().all(|&i| self.left_out[i])
    }

    /// Determines whether one of `refusals` or of those before suspends a file for a macro of the
    /// run.
    fn suspends(&self, refusals: &[Attributed]) -> bool {
        let before = self.refused.iter().map(|r| &r.refusal);
        let mut all = before.chain(refusals.iter().map(|a| &a.refusal));
        all.any(suspends_file)
    }

    /// Leaves out the files `refusals` of typing `typing` lie in, with their warnings; the
    /// refusals that lie in no file not left out already, or in the only file unless `compiled`
    /// (the unit compiled without it, suspended), stay.
    fn leave_out(&mut self, (refusals, compiled): (Vec<Attributed>, bool), typing: usize) -> Vec<Attributed> {
        let mut stay = Vec::new();
        for Attributed { mut refusal, files } in refusals {
            let at: Vec<usize> = files.iter().copied().filter(|&i| !self.left_out[i]).collect();
            if at.is_empty() || self.files.len() == 1 && !compiled {
                stay.push(Attributed { refusal, files });
                continue;
            }
            for &i in &at {
                self.left_out[i] = true;
                self.kept[i] = with_text(&self.files[i], blank(&self.files[i].text));
            }
            let warnings = std::mem::take(&mut refusal.warnings.items);
            let located = self.located.as_ref();
            let in_file =
                |d: &Diagnostic| d.offset.zip(located).is_some_and(|(o, s)| at.contains(&s.index(o)));
            self.warnings.extend(warnings.into_iter().filter(in_file));
            let names = at.iter().map(|&i| self.files[i].name.clone()).collect::<Vec<_>>().join(", ");
            self.refused.push(FileRefusal { file: names, refusal, typing });
        }
        stay
    }
}

/// Determines whether refusal `r` suspends the file it lies in.
fn suspends_file(r: &Refusal) -> bool {
    r.kind == Some(RefusalKind::Suspended)
}

/// Copies file `f`; its text blanked if `blanked`, so that the other files keep their offsets.
pub fn copied(f: &SourceFile, blanked: bool) -> SourceFile {
    with_text(f, if blanked { blank(&f.text) } else { f.text.clone() })
}

fn with_text(f: &SourceFile, text: String) -> SourceFile {
    let mut copy = SourceFile::new(f.name.clone(), text);
    copy.tasty_path.clone_from(&f.tasty_path);
    copy
}

/// `text` with every byte but line breaks a space.
fn blank(text: &str) -> String {
    text.bytes().map(|b| if b == b'\n' { '\n' } else { ' ' }).collect()
}
