//! The report `--report` writes for a build tool, one record per line, its fields separated by
//! tabs, a tab, line feed, carriage return or backslash in a field escaped as `\t`, `\n`, `\r`
//! or `\\`:
//!
//! - `class PATH SOURCE`: a class file written, its path from the output root;
//! - `main CLASS SOURCE`: a class with a `public static void main(String[])`, its binary name;
//! - `problem SEVERITY SOURCE LINE COLUMN OFFSET LINE_TEXT CODE MESSAGE`: an `error` or `warning`,
//!   the line 1-based, the column and the offset in the file 0-based, both in UTF-16 units, all
//!   empty without a position; the code is dotty's message number (`E008`), empty without one.
//!
//! A source is the file as given on the command line.

use jvmgen::ClassBytes;
use lower::FileRefusal;
use std::path::Path;
use syntax::diag::{Diagnostic, Level};
use syntax::source::{SourceFile, Sources};

/// The descriptor of a `main` method the JVM starts.
const MAIN_DESCRIPTOR: &str = "([Ljava/lang/String;)V";

/// The tag of a problem record.
const PROBLEM: &str = "problem";

/// The severity of an error.
const ERROR: &str = "error";

/// The outcome of a run: the files as given and as read, the classes written, the files refused
/// and the warnings.
pub struct Run<'a> {
    pub given: &'a [&'a String],
    pub sources: &'a [SourceFile],
    pub written: &'a [ClassBytes],
    pub refused: &'a [FileRefusal],
    pub warnings: &'a [Diagnostic],
}

/// Writes the report of `run` to `path`, with error `failed` that refuses the run as a whole.
pub fn write(path: &Path, run: &Run, failed: Option<&str>) -> Result<(), String> {
    let sources = Sources::new(run.sources)?;
    let mut out = String::new();
    for c in run.written {
        let source = run.given[c.source];
        record(&mut out, &["class", &format!("{}.class", c.name), source]);
        if has_main(&c.bytes) {
            record(&mut out, &["main", &c.name.replace('/', "."), source]);
        }
    }
    for d in run.warnings {
        problem(&mut out, run, &sources, d);
    }
    for r in run.refused {
        refusal(&mut out, run, &sources, r);
    }
    if let Some(message) = failed {
        record(&mut out, &[PROBLEM, ERROR, "", "", "", "", "", "", message]);
    }
    std::fs::write(path, out).map_err(|e| format!("writing {path:?}: {e}"))
}

/// Writes the problems of refusal `r`: its errors, or one error of its message where it has
/// none, such as a construct the backend does not support.
fn refusal(out: &mut String, run: &Run, sources: &Sources, r: &FileRefusal) {
    if !r.refusal.diags.items.is_empty() {
        return r.refusal.diags.items.iter().for_each(|d| problem(out, run, sources, d));
    }
    let source = run.sources.iter().position(|s| s.name == r.file).map_or("", |i| run.given[i]);
    record(out, &[PROBLEM, ERROR, source, "", "", "", "", "", &r.refusal.what]);
}

/// Writes the problem of diagnostic `d`.
fn problem(out: &mut String, run: &Run, sources: &Sources, d: &Diagnostic) {
    let severity = match d.level {
        Level::Error => ERROR,
        Level::Warning => "warning",
    };
    let code = d.id.map_or_else(String::new, |id| format!("E{:03}", id.code));
    let Some(offset) = d.offset else {
        return record(out, &[PROBLEM, severity, "", "", "", "", "", &code, &d.message]);
    };
    let (file, at) = sources.locate(offset);
    let source = run.given[sources.index(offset)];
    let start = file.start_of_line(at) as usize;
    let text = file.text[start..].split(['\n', '\r']).next().unwrap_or_default();
    let utf16 = |from: usize| file.text[from..at as usize].encode_utf16().count().to_string();
    let line = (file.offset_to_line(at) + 1).to_string();
    record(out, &[PROBLEM, severity, source, &line, &utf16(start), &utf16(0), text, &code, &d.message]);
}

/// Determines whether class file `bytes` has a `public static void main(String[])`.
fn has_main(bytes: &[u8]) -> bool {
    let wanted = classfile::ACC_PUBLIC | classfile::ACC_STATIC;
    let Ok(class) = classfile::read(bytes) else { return false };
    class
        .methods
        .iter()
        .any(|m| m.name == "main" && m.descriptor == MAIN_DESCRIPTOR && m.access & wanted == wanted)
}

/// Appends the record of `fields` to `out`.
fn record(out: &mut String, fields: &[&str]) {
    for (i, f) in fields.iter().enumerate() {
        if i > 0 {
            out.push('\t');
        }
        for c in f.chars() {
            match c {
                '\t' => out.push_str("\\t"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\\' => out.push_str("\\\\"),
                c => out.push(c),
            }
        }
    }
    out.push('\n');
}
