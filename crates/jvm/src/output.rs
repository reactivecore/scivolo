//! The class and TASTy files of a run, written into a directory or jar.

use crate::cli::TimingOutputs;
use jvmgen::ClassBytes;
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;
use syntax::diag::{Diagnostics, Phase};
use syntax::source::SourceFile;
use typer::timings::Timings;
use typer::timings_json::FileSize;

/// Writes `entries` into the jar or directory `out`, the jar's manifest naming `main_class`, the
/// files of a directory on `threads` threads (`jvmgen::files::write`).
pub fn write(
    out: &Path,
    entries: &[(String, &[u8])],
    (main_class, threads): (Option<&str>, usize),
) -> Result<(), String> {
    if out.extension().is_some_and(|e| e == "jar") {
        return jvmgen::jar::write(out, entries, main_class).map_err(|e| format!("writing {out:?}: {e}"));
    }
    jvmgen::files::write(out, entries, threads)
}

/// Adds dotty's warning for each class of `classes`, in their order, whose name differs only in
/// case from that of an earlier one, the first of its lower-case name; a class of the
/// lexicographically first name gets one such warning at most (dotty's
/// `PostProcessor.warnCaseInsensitiveOverwrite`, where it is reported at that class's
/// position). The warnings have no position and come before the summaries of the run's end. `sources` are the files of the unit.
pub fn warn_case_collisions(classes: &[ClassBytes], sources: &[SourceFile], warnings: &mut Diagnostics) {
    let mut found = Diagnostics::default();
    let mut first: HashMap<String, &ClassBytes> = HashMap::new();
    let mut warned: Vec<&str> = Vec::new();
    for class in classes {
        let Some(&earlier) = first.get(&class.name.to_lowercase()) else {
            first.insert(class.name.to_lowercase(), class);
            continue;
        };
        let (c1, c2) = if class.name < earlier.name { (class, earlier) } else { (earlier, class) };
        if c1.name == c2.name || warned.contains(&c1.name.as_str()) {
            continue;
        }
        warned.push(&c1.name);
        let file_name =
            |c: &ClassBytes| sources.get(c.source).map(|s| s.name.rsplit('/').next().unwrap_or(""));
        let addendum = match file_name(c2) {
            Some(name) if c1.source != c2.source => format!(" (defined in {name})"),
            _ => String::new(),
        };
        let nicify = |c: &ClassBytes| c.name.replace('/', ".");
        found.warning_unpositioned(format!(
            "Generated class {} differs only in case from {}{addendum}.\n  Such classes will overwrite one \
             another on case-insensitive filesystems.",
            nicify(c1),
            nicify(c2)
        ));
    }
    found.items.iter_mut().for_each(|d| d.phase = Phase::Erasure);
    let end = warnings.items.iter().position(|d| d.phase == Phase::RunEnd).unwrap_or(warnings.items.len());
    warnings.items.splice(end..end, found.items);
}

/// Prints the timings of the run of `sources` that took `total` and writes them as JSON
/// (`Timings::json`), each if `asked`.
pub fn timings(
    asked: &TimingOutputs,
    timings: &Timings,
    total: Duration,
    sources: &[SourceFile],
) -> Result<(), String> {
    if asked.print {
        timings.lines(total).iter().for_each(|line| eprintln!("{line}"));
    }
    let Some(path) = &asked.json else { return Ok(()) };
    let size = |s: &SourceFile| FileSize {
        name: s.name.clone(),
        lines: s.text.lines().count(),
        bytes: s.text.len(),
    };
    let sizes: Vec<FileSize> = sources.iter().map(size).collect();
    std::fs::write(path, timings.json(total, &sizes)).map_err(|e| format!("writing {path:?}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::warn_case_collisions;
    use jvmgen::ClassBytes;
    use syntax::diag::Diagnostics;
    use syntax::source::SourceFile;

    #[test]
    fn warns_of_class_names_differing_only_in_case() {
        let class = |name: &str, source| ClassBytes {
            name: name.to_owned(),
            bytes: Vec::new(),
            tasty: None,
            source,
            non_local: None,
        };
        let classes = [class("foo", 0), class("Foo", 0), class("p/FOO", 1), class("FOO", 1), class("Bar", 0)];
        let sources = [
            SourceFile::new(String::from("a/Case.scala"), String::new()),
            SourceFile::new(String::from("Other.scala"), String::new()),
        ];
        let mut warnings = Diagnostics::default();
        warn_case_collisions(&classes, &sources, &mut warnings);
        let messages: Vec<&str> = warnings.items.iter().map(|w| w.message.as_str()).collect();
        assert_eq!(messages.len(), 2, "{messages:?}");
        assert!(
            messages[0].starts_with("Generated class Foo differs only in case from foo.\n"),
            "{}",
            messages[0]
        );
        assert!(
            messages[1]
                .starts_with("Generated class FOO differs only in case from foo (defined in Case.scala).")
        );
        assert!(warnings.items.iter().all(|w| w.offset.is_none()));
    }
}
