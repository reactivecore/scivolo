//! Requires each program of `tests/js/neg`, from dotty's `tests/neg-scalajs`, to fail with errors
//! on exactly the lines its `// error` markers, and under `-Werror` its `// warn` markers, name,
//! as often as they name them.

use crate::{compile, root, scala_files};
use std::collections::BTreeMap;
use std::path::Path;

/// The directory of `tests/js` of the programs with `// error` markers.
pub const NEG: &str = "neg";
/// The marker of a line dotty reports an error on.
const ERROR_MARKER: &str = "// error";
/// The marker of a line dotty reports a warning on.
const WARN_MARKER: &str = "// warn";
/// The option making warnings fail a run.
const WERROR: &str = "-Werror";

/// The beginning of a line of scivolo-js's output with a warning.
const WARNING_LINE: &str = "warning: ";

/// Tells whether program `text` makes warnings fatal.
fn is_fatal(text: &str) -> bool {
    text.lines().any(|l| l.starts_with("//> using options") && l.contains(WERROR))
}

/// Counts the errors each line of `text` expects, by its number.
fn expected(text: &str) -> BTreeMap<usize, usize> {
    let fatal = is_fatal(text);
    let count =
        |l: &str| l.matches(ERROR_MARKER).count() + if fatal { l.matches(WARN_MARKER).count() } else { 0 };
    let lines = text.lines().enumerate().map(|(i, l)| (i + 1, count(l)));
    lines.filter(|&(_, n)| n > 0).collect()
}

/// Counts the errors of `output` in file `name`, `name:line:column: `, by line, and its warnings
/// if `fatal`.
fn reported(output: &str, name: &str, fatal: bool) -> BTreeMap<usize, usize> {
    let mut out = BTreeMap::new();
    let prefix = format!("{name}:");
    for (at, _) in output.match_indices(prefix.as_str()) {
        let line_start = output[..at].rfind('\n').map_or(0, |i| i + 1);
        if !fatal && output[line_start..].starts_with(WARNING_LINE) {
            continue;
        }
        let rest = &output[at + prefix.len()..];
        let mut parts = rest.splitn(3, ':');
        let (Some(line), Some(column), Some(tail)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        if column.parse::<usize>().is_ok() && tail.starts_with(' ') {
            line.parse::<usize>().into_iter().for_each(|n| *out.entry(n).or_insert(0) += 1);
        }
    }
    out
}

#[test]
fn neg_programs_fail_on_the_lines_dotty_reports() {
    let mut failures = Vec::new();
    for source in scala_files(&Path::new("tests/js").join(NEG)) {
        let name = source.file_name().expect("a file name").to_string_lossy().into_owned();
        let text = std::fs::read_to_string(root().join(&source)).expect("a neg program");
        match compile(std::slice::from_ref(&source), &format!("{NEG}/{name}"), &[]) {
            Ok(_) => failures.push(format!("{name}: compiled")),
            Err(e) if e.contains("panicked") => failures.push(format!("{name}: {e}")),
            Err(e) => {
                let (want, got) = (expected(&text), reported(&e, &name, is_fatal(&text)));
                if want != got {
                    failures.push(format!("{name}: errors by line {got:?}, dotty's {want:?}:\n{e}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
