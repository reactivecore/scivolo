//! The comparison of dotty's class files with ours: raw bytes first, then the trees under
//! `CLASS_RULES`.

mod annotations;
mod attributes;
mod code;
mod constants;
mod decode;
mod frames;
mod opcodes;

use std::fs;
use std::path::{Path, PathBuf};

pub use decode::decode;

use crate::rules::{CLASS_RULES, POOL_LAYOUT, explain};
use crate::tree::{Difference, compare};

/// The outcome of comparing one file of dotty's output directory with ours.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// The bytes are equal, or the trees up to the rules named.
    Same(Vec<&'static str>),
    /// The differences no rule explains, formatted `path: dotty … ours …`.
    Differs(Vec<String>),
    /// Only our output has the file.
    OnlyOurs,
    /// Only dotty's output has the file.
    OnlyDotty,
}

/// A file's path relative to the output directories and its outcome.
pub struct FileOutcome {
    pub name: String,
    pub outcome: Outcome,
}

/// Compares the class files of dotty's output directory `dotty` with those of ours, `ours`, and
/// whether each `.tasty` file is in both; sorted by path.
pub fn compare_dirs(dotty: &Path, ours: &Path) -> Result<Vec<FileOutcome>, String> {
    let mut names = Vec::new();
    for dir in [dotty, ours] {
        files(dir, dir, &mut names)?;
    }
    names.sort();
    names.dedup();
    names
        .into_iter()
        .map(|name| {
            let (d, o) = (dotty.join(&name), ours.join(&name));
            let outcome = match (d.exists(), o.exists()) {
                (true, false) => Outcome::OnlyDotty,
                (false, _) => Outcome::OnlyOurs,
                _ if name.extension().is_some_and(|e| e == "tasty") => Outcome::Same(Vec::new()),
                _ => compare_files(&read(&d)?, &read(&o)?),
            };
            Ok(FileOutcome { name: name.to_string_lossy().into_owned(), outcome })
        })
        .collect()
}

/// Compares dotty's class file `dotty` with ours, `ours`.
pub fn compare_files(dotty: &[u8], ours: &[u8]) -> Outcome {
    if dotty == ours {
        return Outcome::Same(Vec::new());
    }
    let (d, o) = match (decode(dotty), decode(ours)) {
        (Ok(d), Ok(o)) => (d, o),
        (d, o) => {
            let error = |side: &str, r: Result<_, String>| r.err().map(|e| format!("{side} unreadable: {e}"));
            return Outcome::Differs(error("dotty", d).into_iter().chain(error("ours", o)).collect());
        }
    };
    let mut differences = Vec::new();
    compare(&d, &o, &mut Vec::new(), &mut differences);
    if differences.is_empty() {
        return Outcome::Same(vec![POOL_LAYOUT.name]);
    }

    let mut rules = Vec::new();
    let mut unexplained = Vec::new();
    for d in &differences {
        match explain(CLASS_RULES, d) {
            Some(rule) if !rules.contains(&rule.name) => rules.push(rule.name),
            Some(_) => {}
            None => unexplained.push(shown(d)),
        }
    }
    if unexplained.is_empty() { Outcome::Same(rules) } else { Outcome::Differs(unexplained) }
}

/// Formats a difference, e.g. `method f()V: Code[3]: dotty 3: iload_1 ours 3: iload_2`.
fn shown(d: &Difference) -> String {
    format!("{}: dotty {} ours {}", d.location(), d.dotty, d.ours)
}

/// Adds the paths relative to `root` of the class and TASTy files under `dir`.
fn files(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries {
        let path = entry.map_err(|e| format!("{}: {e}", dir.display()))?.path();
        if path.is_dir() {
            files(root, &path, out)?;
        } else if path.extension().is_some_and(|e| e == "class" || e == "tasty") {
            out.push(path.strip_prefix(root).map_err(|e| e.to_string())?.to_owned());
        }
    }
    Ok(())
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}
