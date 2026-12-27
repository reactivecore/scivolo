//! What the compile drivers share: reading sources and options, and printing a run's outcome.

use crate::directives::Directives;
use crate::{FileRefusal, Isolated, Options, Refusal};
use classfile::Jdk;
use std::path::Path;
use syntax::diag::{Diagnostics, Level, Pass};
use syntax::source::{SourceFile, Sources};
use tasty::Universe;

/// Reads the source files `files`, each named by its path from the working directory, and adds
/// the options of their `//> using options` directives to `options`. Refuses a file it cannot
/// read and a directive the frontend does not honour.
pub fn read_sources(files: &[&String], options: &mut Vec<String>) -> Result<Vec<SourceFile>, String> {
    let read = |f: &&String| {
        let text = std::fs::read_to_string(f).map_err(|e| format!("reading {f}: {e}"))?;
        options.extend(directives(&text)?.options.into_iter().map(str::to_owned));
        Ok(SourceFile::new(relative_path(f), text))
    };
    files.iter().map(read).collect()
}

/// Reads the `//> using` directives of source `text`; refuses the first one the frontend does
/// not honour, naming it.
pub fn directives(text: &str) -> Result<Directives<'_>, String> {
    crate::directives::directives(text, libimage::SCALA)
        .map_err(|d| format!("the typer does not support {d}"))
}

/// Reads the `//> using` directives of source `text` for a run in the VM, whose link-time values
/// are those of a release build: refuses also `nativeMode`.
pub fn directives_to_run(text: &str) -> Result<Directives<'_>, String> {
    let found = directives(text)?;
    match found.mode {
        Some(_) => Err(format!("the VM does not support `//> using {}`", crate::directives::MODE)),
        None => Ok(found),
    }
}

/// Determines the refusal of option `o`, which the frontend does not implement.
fn refused_option(o: &str) -> String {
    format!("the typer does not support option `{o}`")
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
    Options::checked(options).map_err(|o| refused_option(&o))
}

/// Reads the compiler options `options` as `checked_options` does; if sbt's Zinc runs the compile
/// (`zinc`), leaves out the arguments that are neither an option nor the value of one
/// (`Yimplicit-to-given`): dotty takes them for source files, and its bridge to Zinc ignores those.
pub fn checked_options_of_build(options: &[&str], zinc: bool) -> Result<Options, String> {
    let mut options = options.to_vec();
    loop {
        let refused = match Options::checked(&options) {
            Ok(checked) => return Ok(checked),
            Err(refused) => refused,
        };
        let stray = options.iter().rposition(|o| zinc && *o == refused && !o.starts_with('-'));
        options.remove(stray.ok_or_else(|| refused_option(&refused))?);
    }
}

/// Makes the sources compiled in `u` see the API of the JDK, as of the Java release `release` of
/// `-java-output-version` if one is given; refuses a release the JDK does not have.
pub fn use_jdk(u: &mut Universe, release: Option<u16>) -> Result<(), String> {
    let jdk = release.map_or_else(|| Ok(Jdk::default()), Jdk::of_release);
    u.set_jdk(jdk.map_err(|e| format!("the typer does not support `-java-output-version`: {e}"))?);
    u.set_java_release(release);
    Ok(())
}

/// Determines the outcome of a run whose sources were refused as a whole for `refusal`: one
/// refusal without a file, and the warnings it holds.
pub fn refused_whole<R: Default>(mut refusal: Refusal) -> Isolated<R> {
    let diags = std::mem::take(&mut refusal.warnings);
    let refused = vec![FileRefusal { file: String::new(), refusal, typing: 1 }];
    Isolated { diags, refused, typings: 1, ..Isolated::default() }
}

/// The files of a run the frontend refused, and the typings it took.
pub struct Refused<'a> {
    pub refused: &'a [FileRefusal],
    pub typings: usize,
    /// Whether the run wrote the output of the files the frontend accepts.
    pub leave_out_refused: bool,
}

/// Prints the messages `shown` gives to stderr; determines whether the run fails: it has
/// refusals or `fatal`. Refuses `sources` that do not fit in one run.
pub fn report(
    run: &Refused,
    fatal: Option<&str>,
    (warnings, sources): (&Diagnostics, &[SourceFile]),
) -> Result<bool, String> {
    shown(run, fatal, (warnings, sources))?.iter().for_each(|s| eprintln!("{}", s.text));
    Ok(fatal.is_some() || !run.refused.is_empty())
}

/// The `Place::pass` of a positioned warning that no `Pass` reported, as the lowering's.
const LATER_PASS: usize = 2 + Pass::Inlining as usize;

/// A message of a run's outcome, and its place among those of the processes of a run (ADR 0158).
pub struct Shown {
    pub place: Place,
    pub text: String,
}

/// Where a message goes among those of the processes of a run, in the order of the fields.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    /// 0 for a refusal, 1 for a warning, 2 for the refusal of fatal warnings.
    pub section: usize,
    /// A warning's `Phase`.
    pub phase: usize,
    /// A warning's pass: 0 unpositioned and of no pass, 1 + its `Pass`, else `LATER_PASS`; 0 for
    /// a refusal, which the process of a file group may mark.
    pub pass: usize,
    /// The file of the message: its pass's, else its position's.
    pub file: usize,
}

/// Determines the messages of `run` on stderr: the refusals, the first of each typing under
/// `--leave-out-refused` after its number, then the warnings of `warnings` on `sources`, then
/// `fatal`. Refuses `sources` that do not fit in one run.
pub fn shown(
    run: &Refused,
    fatal: Option<&str>,
    (warnings, sources): (&Diagnostics, &[SourceFile]),
) -> Result<Vec<Shown>, String> {
    let file_named = |name: &str| sources.iter().position(|s| s.name == name).unwrap_or(0);
    let mut shown = Vec::new();
    if run.leave_out_refused {
        shown.push(Shown { place: Place::default(), text: format!("typings: {}", run.typings) });
    }
    for (i, r) in run.refused.iter().enumerate() {
        let place = Place { file: file_named(r.file.split(", ").next().unwrap_or("")), ..Place::default() };
        let text = format!("{}: {}", r.file, r.refusal.one_line());
        match run.leave_out_refused && (i == 0 || run.refused[i - 1].typing != r.typing) {
            true => shown.push(Shown { place, text: format!("typing {}\n{text}", r.typing) }),
            false => shown.push(Shown { place, text }),
        }
    }
    shown.extend(warnings_shown(sources, warnings)?);
    let place = Place { section: 2, ..Place::default() };
    shown.extend(fatal.map(|message| Shown { place, text: message.to_owned() }));
    Ok(shown)
}

/// Prints the warnings of `diags` on `sources` to stderr, each as `warning: FILE:LINE:COLUMN:
/// message`, and determines whether there is one. Refuses `sources` that do not fit in one run.
pub fn print_warnings(sources: &[SourceFile], diags: &Diagnostics) -> Result<bool, String> {
    let warnings = warnings_shown(sources, diags)?;
    warnings.iter().for_each(|w| eprintln!("{}", w.text));
    Ok(!warnings.is_empty())
}

/// Determines the messages of the warnings of `diags` on `sources`, each `warning:
/// FILE:LINE:COLUMN: message`, those `-Wconf` made errors or infos with `error:` or `info:`.
/// Refuses `sources` that do not fit in one run.
fn warnings_shown(sources: &[SourceFile], diags: &Diagnostics) -> Result<Vec<Shown>, String> {
    let warnings = &diags.items;
    if warnings.is_empty() {
        return Ok(Vec::new());
    }
    let located = Sources::new(sources)?;
    let shown = warnings.iter().map(|w| {
        let at = w.offset.map_or_else(String::new, |o| format!("{}: ", crate::position(&located, o)));
        let (pass, file) = match (w.reported, w.offset) {
            (Some(r), _) => (1 + r.pass as usize, r.file),
            (None, Some(o)) => (LATER_PASS, located.index(o)),
            (None, None) => (0, 0),
        };
        let place = Place { section: 1, phase: w.phase as usize, pass, file };
        let level = match w.level {
            Level::Error => "error",
            Level::Warning => "warning",
            Level::Info => "info",
        };
        Shown { place, text: format!("{level}: {at}{}", w.message) }
    });
    Ok(shown.collect())
}

#[cfg(test)]
mod tests {
    use super::{checked_options, checked_options_of_build, directives, directives_to_run};

    #[test]
    fn every_driver_refuses_a_directive_and_an_option_with_one_message() {
        let directive = directives("//> using resourceDir res\n").err();
        assert_eq!(directive.as_deref(), Some("the typer does not support `//> using resourceDir`"));
        let option = "the typer does not support option `-Xprint:typer`";
        assert_eq!(checked_options(&["-Xprint:typer"]).err().as_deref(), Some(option));
    }

    #[test]
    fn arguments_that_are_no_options_are_ignored_under_zinc_only() {
        let options = ["-release", "17", "Yimplicit-to-given", "-Werror", "Yfoo"];
        let checked = checked_options_of_build(&options, true).unwrap();
        assert!(checked.werror && checked.java_output_version == Some(17));
        let refused = |options: &[&str], zinc| checked_options_of_build(options, zinc).err();
        assert!(refused(&options, false).is_some_and(|e| e.contains("`Yimplicit-to-given`")));
        assert!(refused(&["Yfoo", "-Xprint:typer"], true).is_some_and(|e| e.contains("`-Xprint:typer`")));
    }

    #[test]
    fn a_run_in_the_vm_refuses_a_native_mode() {
        let text = "//> using nativeMode debug\n";
        assert_eq!(directives(text).map(|d| d.mode), Ok(Some("debug")));
        let refused = directives_to_run(text).err();
        assert_eq!(refused.as_deref(), Some("the VM does not support `//> using nativeMode`"));
    }
}
