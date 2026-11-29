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

/// The output of the files a unit accepts, its warnings, the refusals of the others, the
/// number of times the unit was typed and the time of its stages over all typings.
pub struct Isolated<R> {
    pub out: R,
    pub diags: Diagnostics,
    pub refused: Vec<FileRefusal>,
    pub typings: usize,
    pub timings: Timings,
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
    compile_isolated(open, files, cfg, macros, (crate::Backend::Native, generate))
}

/// Compiles `files` as `compile_units` does, each attempt in a universe from `open`; the
/// refusals of an attempt that lie in some files leave them out, blanked so that the others keep
/// their offsets, and the rest is compiled again, so that a file needing a refused one is
/// refused in turn. Refuses the whole unit where it has one file, or no refusal of an attempt
/// lies in a file not left out already, naming the first file refused before, if any. The warnings
/// of the files left out come before those of the outcome, in the unit's warnings or the whole
/// unit's refusal.
pub fn compile_isolated<R>(
    open: &mut dyn FnMut() -> Universe,
    files: &[SourceFile],
    cfg: Config,
    mut macros: Option<&mut dyn Macros>,
    (backend, mut generate): (
        crate::Backend,
        impl FnMut(&mut crate::Lower, TNodeId, crate::output::Pickles) -> crate::Result<R>,
    ),
) -> Result<Isolated<R>, Refusal> {
    let mut kept: Vec<SourceFile> = files.iter().map(|f| with_text(f, f.text.clone())).collect();
    let mut left_out = vec![false; files.len()];
    let mut refused = Vec::new();
    let mut typings = 0;
    let mut timings = Timings::default();
    let located = Sources::new(files).ok();
    let mut left_out_warnings = Vec::new();
    loop {
        typings += 1;
        let start = Started::now();
        let mut u = open();
        timings.add(Stage::Open, start);
        let generate = (backend, &mut generate);
        let lent = macros.as_deref_mut().map(|m| m as &mut dyn Macros);
        match compile_attributed(&mut u, &kept, cfg, lent, generate, &mut timings) {
            Ok((out, mut diags)) => {
                diags.items.splice(0..0, left_out_warnings);
                return Ok(Isolated { out, diags, refused, typings, timings });
            }
            Err(mut refusals) => {
                let before = refused.len();
                for Attributed { mut refusal, files: at } in std::mem::take(&mut refusals) {
                    let at: Vec<usize> = at.into_iter().filter(|&i| !left_out[i]).collect();
                    if at.is_empty() || files.len() == 1 {
                        refusals.push(Attributed { refusal, files: at });
                        continue;
                    }
                    for &i in &at {
                        left_out[i] = true;
                        kept[i] = with_text(&files[i], blank(&files[i].text));
                    }
                    let warnings = std::mem::take(&mut refusal.warnings.items);
                    let in_file = |d: &Diagnostic| {
                        d.offset.zip(located.as_ref()).is_some_and(|(o, s)| at.contains(&s.index(o)))
                    };
                    left_out_warnings.extend(warnings.into_iter().filter(in_file));
                    let names = at.iter().map(|&i| files[i].name.clone()).collect::<Vec<_>>().join(", ");
                    refused.push(FileRefusal { file: names, refusal, typing: typings });
                }
                if refused.len() == before {
                    let mut refusal = refusals.swap_remove(0).refusal;
                    if let Some(first) = refused.first() {
                        refusal.what = format!(
                            "{}, after refusing {}: {}",
                            refusal.what, first.file, first.refusal.what
                        );
                    }
                    refusal.warnings.items.splice(0..0, left_out_warnings);
                    return Err(refusal);
                }
            }
        }
    }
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
