//! The report `--report` writes for a build tool, one record per line, its fields separated by
//! tabs, a tab, line feed, carriage return or backslash in a field escaped as `\t`, `\n`, `\r`
//! or `\\`:
//!
//! - `class PATH SOURCE [BINARY NAME]`: a class file written, its path from the output root;
//!   under `--zinc-api`, for a class that is not local, its binary name and its name in Scala
//!   (`p.O$.C` for `p/O$C`);
//! - `api SOURCE NAME KIND TOP_LEVEL PUBLIC ABSTRACT BASES ANNOTATIONS`: under `--zinc-api`, the
//!   part of a class's API that sbt's test discovery reads, the kind `class`, `trait` or
//!   `object`, the base classes in linearization order as paths (`p.O.C`) and the annotation
//!   classes by full name, each list's names separated by line feeds;
//! - `def NAME PUBLIC MAIN ANNOTATIONS`: a method of the `api` record before it that carries
//!   annotations or is a `main`;
//! - `dep FROM CONTEXT ON`: under `--zinc-api`, class `FROM` depends on class `ON` of the run's
//!   sources, both by their names in Scala, the context Zinc's `DependencyContext`
//!   (`DependencyByMemberRef`);
//! - `binary SOURCE FROM CONTEXT BINARY ENTRY`: under `--zinc-api`, class `FROM` of `SOURCE`
//!   depends on a class of the class path of binary name `BINARY`, read from `ENTRY`: a jar, a
//!   class file of a directory (beside its TASTy file), empty for the JDK's;
//! - `use CLASS NAME SCOPES`: under `--zinc-api`, class `CLASS` uses name `NAME` in Zinc's
//!   `UseScope`s `SCOPES`, a list;
//! - `main CLASS SOURCE`: a class with a `public static void main(String[])`, its binary name;
//! - `problem SEVERITY SOURCE LINE COLUMN OFFSET LINE_TEXT CODE MESSAGE`: an `error` or `warning`,
//!   the line 1-based, the column and the offset in the file 0-based, both in UTF-16 units, all
//!   empty without a position; the code is dotty's message number (`E008`), empty without one.
//!
//! A source is the file as given on the command line.

use jvmgen::{ApiKind, ClassApi, ClassBytes, MAIN_DESCRIPTOR};
use lower::FileRefusal;
use std::path::{Path, PathBuf};
use syntax::diag::{Diagnostic, Level};
use syntax::source::{SourceFile, Sources};
use typer::sbt::Dependencies;

/// The tag of a problem record.
const PROBLEM: &str = "problem";

/// The tag of a class record.
const CLASS: &str = "class";

/// The tag of a main class record.
const MAIN: &str = "main";

/// The separator of the names of a list field.
const NAMES: &str = "\n";

/// The severity of an error.
const ERROR: &str = "error";

/// The outcome of a run: the files as given and as read, the classes written, the files refused,
/// the warnings, and the dependencies with the class path entries they index, `None` for the
/// JDK's.
pub struct Run<'a> {
    pub given: &'a [&'a String],
    pub sources: &'a [SourceFile],
    pub written: &'a [ClassBytes],
    pub refused: &'a [FileRefusal],
    pub warnings: &'a [Diagnostic],
    pub deps: (&'a Dependencies, &'a [Option<&'a PathBuf>]),
}

/// Writes the report of `run` to `path`, with error `failed` that refuses the run as a whole.
pub fn write(path: &Path, run: &Run, failed: Option<&str>) -> Result<(), String> {
    let sources = Sources::new(run.sources)?;
    let mut out = String::new();
    for c in run.written {
        let source = run.given[c.source];
        let path = format!("{}.class", c.name);
        match &c.non_local {
            Some(n) => {
                record(&mut out, &[CLASS, &path, source, &c.name.replace('/', "."), &n.name]);
                if let Some(api) = &n.api {
                    class_api(&mut out, source, &n.name, api);
                }
            }
            None => record(&mut out, &[CLASS, &path, source]),
        }
        if has_main(&c.bytes) {
            record(&mut out, &[MAIN, &c.name.replace('/', "."), source]);
        }
    }
    dependencies(&mut out, run);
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

/// Writes the `api` and `def` records of class `name` of `source`.
fn class_api(out: &mut String, source: &str, name: &str, api: &ClassApi) {
    let kind = match api.kind {
        ApiKind::Class => CLASS,
        ApiKind::Trait => "trait",
        ApiKind::Module => "object",
    };
    let flags = [api.top_level, api.public, api.is_abstract].map(|f| f.to_string());
    let (bases, annotations) = (api.bases.join(NAMES), api.annotations.join(NAMES));
    record(out, &["api", source, name, kind, &flags[0], &flags[1], &flags[2], &bases, &annotations]);
    for d in &api.defs {
        let (public, main) = (d.public.to_string(), d.main.to_string());
        record(out, &["def", &d.name, &public, &main, &d.annotations.join(NAMES)]);
    }
}

/// Writes the `dep`, `binary` and `use` records of the run.
fn dependencies(out: &mut String, run: &Run) {
    let (deps, entries) = run.deps;
    for d in &deps.classes {
        record(out, &["dep", &d.from, d.context.zinc_name(), &d.on]);
    }
    for d in &deps.binaries {
        let on_jvm = d.origin.as_ref().and_then(|(entry, file)| Some((entries[*entry]?, file)));
        let entry = on_jvm.map_or_else(String::new, |(path, file)| {
            match path.is_dir() {
                true => path
                    .join(file.strip_suffix(".tasty").map_or_else(|| file.clone(), |f| format!("{f}.class"))),
                false => path.clone(),
            }
            .to_string_lossy()
            .into_owned()
        });
        record(out, &["binary", run.given[d.source], &d.from, d.context.zinc_name(), &d.binary, &entry]);
    }
    for u in &deps.used {
        let scopes = if u.sealed { ["Default", "PatMatTarget"].join(NAMES) } else { "Default".to_owned() };
        record(out, &["use", &u.class, &u.name, &scopes]);
    }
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
        .any(|m| m.name == names::nme::MAIN && m.descriptor == MAIN_DESCRIPTOR && m.access & wanted == wanted)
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
