//! Refusals of a unit attributed to its source files, and positions as refusals print them.

use crate::Refusal;
use syntax::ast::span::MAX_SOURCE_LEN;
use syntax::diag::{Diagnostic, Diagnostics, Level};
use syntax::source::{Offset, SourceFile, Sources};

/// A refusal of a unit and the indices of the files it lies in, none if it lies in no file.
pub struct Attributed {
    pub refusal: Refusal,
    pub files: Vec<usize>,
}

/// The refusal for the errors among `diags`, if any, in the files they are in, none if one of them
/// has no position or lies in a Java source, which follows the `scala` Scala files of `sources`.
pub fn type_errors(diags: &Diagnostics, (sources, scala): (&Sources, usize)) -> Vec<Attributed> {
    if !diags.has_errors() {
        return Vec::new();
    }
    let errors = diags.items.iter().filter(|d| d.level == Level::Error);
    let file = |d: &Diagnostic| d.offset.map(|o| sources.index(o)).filter(|&i| i < scala);
    let mut files: Vec<usize> = errors.map(file).collect::<Option<_>>().unwrap_or_default();
    files.sort_unstable();
    files.dedup();
    vec![Attributed { refusal: refusal("type errors", diags, sources), files }]
}

/// Makes the refusal of the typer's record `r` in the file of `sources` it lies in, holding the
/// warnings of `parsed`.
pub fn typer_refusal(sources: &Sources, parsed: &Diagnostics, r: typer::Recorded) -> Attributed {
    let what = format!("the typer does not support {}{}", r.text, at_point(sources, r.at));
    let refusal = Refusal { warnings: warnings_of(parsed), kind: Some(r.kind), ..Refusal::new(what) };
    Attributed { refusal, files: file_at(sources, r.at) }
}

/// Copies the Java sources of `u`, which follow a run's Scala files in its offsets.
pub fn java_files(u: &tasty::Universe) -> Vec<SourceFile> {
    let sources = u.java_sources().unwrap_or_default();
    sources.files().iter().map(|(name, text)| SourceFile::new(name.clone(), text.clone())).collect()
}

/// The index of the file the point of `at` is in, if it has one in `sources`.
pub fn file_at(sources: &Sources, at: syntax::ast::Span) -> Vec<usize> {
    match at.exists() && !at.is_in_other_source() {
        true => vec![sources.index(at.without_inlined_call().point())],
        false => Vec::new(),
    }
}

/// Makes a refusal `what` listing and holding the errors among `diags` dotty's reporter shows, each
/// with its position in `sources`, and holding the warnings among them.
pub fn refusal(what: &str, diags: &Diagnostics, sources: &Sources) -> Refusal {
    let shown = diags.unique().into_iter().filter(|d| d.level == Level::Error);
    let items: Vec<Diagnostic> = shown.cloned().collect();
    let listed = items.iter().map(|d| {
        let located = d.offset.filter(|&o| (o as usize) < MAX_SOURCE_LEN);
        let at = located.map_or_else(String::new, |o| format!("{}: ", position(sources, o)));
        format!("\n  {at}{}", d.message)
    });
    let what = format!("{what}:{}", listed.collect::<String>());
    let diags_shown = Diagnostics { items, ..Diagnostics::default() };
    Refusal { diags: diags_shown, warnings: warnings_of(diags), ..Refusal::new(what) }
}

/// Collects the warnings among `diags` dotty's reporter shows, with the `@nowarn` annotations.
pub fn warnings_of(diags: &Diagnostics) -> Diagnostics {
    let shown = diags.unique().into_iter().filter(|d| d.level == Level::Warning);
    Diagnostics { items: shown.cloned().collect(), nowarns: diags.nowarns.clone() }
}

/// ` at FILE:LINE:COLUMN` of the point of `at`, if it has one in `sources`.
pub fn at_point(sources: &Sources, at: syntax::ast::Span) -> String {
    match at.exists() && !at.is_in_other_source() {
        true => format!(" at {}", position(sources, at.without_inlined_call().point())),
        false => String::new(),
    }
}

/// `FILE:LINE:COLUMN` of `offset`, the line 1-based and the column 0-based, as dotty prints them.
pub fn position(sources: &Sources, offset: Offset) -> String {
    let (file, at) = sources.locate(offset);
    format!("{}:{}:{}", file.name, file.shown_line(at) + 1, file.column(at))
}
