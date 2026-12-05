//! What the compile drivers share: reading sources and options, and printing a run's outcome.

use crate::{FileRefusal, Isolated, Options, Refusal};
use std::path::Path;
use syntax::diag::{Diagnostics, Level};
use syntax::source::{SourceFile, Sources};

/// The Scala version whose `//> using scala` directives the frontend honours.
const SCALA: &str = "3.9.0";

/// Reads the source files `files`, each named by its path from the working directory, and adds
/// the options of their `//> using options` directives to `options`. Refuses a file it cannot
/// read and a directive the frontend does not honour.
pub fn read_sources(files: &[&String], options: &mut Vec<String>) -> Result<Vec<SourceFile>, String> {
    let read = |f: &&String| {
        let text = std::fs::read_to_string(f).map_err(|e| format!("reading {f}: {e}"))?;
        let directives = crate::directives::directives(&text, SCALA)
            .map_err(|d| format!("the typer does not support {d}"))?;
        options.extend(directives.options.into_iter().map(str::to_owned));
        Ok(SourceFile::new(relative_path(f), text))
    };
    files.iter().map(read).collect()
}

/// Determines path `f` from the working directory, the source root (dotty's
/// `SourceFile.relativePath`).
pub fn relative_path(f: &str) -> String {
    let cwd = std::env::current_dir().ok();
    let under = cwd.as_deref().and_then(|cwd| Path::new(f).strip_prefix(cwd).ok());
    under.map_or_else(|| f.to_owned(), |p| p.to_string_lossy().into_owned())
}

/// Reads compiler options `options` as `Options::checked` does; refuses the first option the
/// frontend does not implement, naming it.
pub fn checked_options(options: &[&str]) -> Result<Options, String> {
    Options::checked(options).map_err(|o| format!("the typer does not support option `{o}`"))
}

/// Determines the outcome of a run whose sources were refused as a whole for `refusal`: one
/// refusal without a file, and the warnings it holds.
pub fn refused_whole<R: Default>(mut refusal: Refusal) -> Isolated<R> {
    let diags = std::mem::take(&mut refusal.warnings);
    let refused = vec![FileRefusal { file: String::new(), refusal, typing: 1 }];
    Isolated { out: R::default(), diags, refused, typings: 1, timings: Default::default() }
}

/// The files of a run the frontend refused, and the typings it took.
pub struct Refused<'a> {
    pub refused: &'a [FileRefusal],
    pub typings: usize,
    /// Whether the run wrote the output of the files the frontend accepts.
    pub leave_out_refused: bool,
}

/// Prints the refusals of `run` to stderr, the first of each typing under `--leave-out-refused`
/// after its number, then the warnings of `warnings` on `sources`, then `fatal`; determines
/// whether the run fails: it has refusals or `fatal`. Refuses `sources` that do not fit in one
/// run.
pub fn report(
    run: &Refused,
    fatal: Option<&str>,
    (warnings, sources): (&Diagnostics, &[SourceFile]),
) -> Result<bool, String> {
    if run.leave_out_refused {
        eprintln!("typings: {}", run.typings);
    }
    for (i, r) in run.refused.iter().enumerate() {
        if run.leave_out_refused && (i == 0 || run.refused[i - 1].typing != r.typing) {
            eprintln!("typing {}", r.typing);
        }
        eprintln!("{}: {}", r.file, r.refusal.one_line());
    }
    print_warnings(sources, warnings)?;
    if let Some(message) = fatal {
        eprintln!("{message}");
    }
    Ok(fatal.is_some() || !run.refused.is_empty())
}

/// Prints the warnings of `diags` on `sources` to stderr, each as `warning: FILE:LINE:COLUMN:
/// message`, and determines whether there is one. Refuses `sources` that do not fit in one run.
pub fn print_warnings(sources: &[SourceFile], diags: &Diagnostics) -> Result<bool, String> {
    let warnings: Vec<_> = diags.items.iter().filter(|d| d.level == Level::Warning).collect();
    if warnings.is_empty() {
        return Ok(false);
    }
    let located = Sources::new(sources)?;
    for w in &warnings {
        let at = w.offset.map_or_else(String::new, |o| format!("{}: ", crate::position(&located, o)));
        eprintln!("warning: {at}{}", w.message);
    }
    Ok(true)
}
