//! Compiles each program `tests/jvm/<name>` that `tests/js/<name>/sjsir` holds dotty's Scala.js IR
//! of with scivolo-js and requires dotty's `.sjsir` files: the same files with the same bytes, but
//! for the order of the static forwarders, which dotty takes from a hash set of member names.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use sjsir::{ClassDef, MemberNamespace, Version};

/// The lines of context around the first difference of two printed members.
const CONTEXT_LINES: usize = 12;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Collects the `.sjsir` files under `dir`, by their path from it.
fn sjsir_files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut todo = vec![dir.to_owned()];
    while let Some(d) = todo.pop() {
        for entry in std::fs::read_dir(&d).unwrap_or_else(|e| panic!("reading {d:?}: {e}")) {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                todo.push(path);
            } else if path.extension().is_some_and(|x| x == "sjsir") {
                let name = path.strip_prefix(dir).expect("a file under dir").to_string_lossy().into_owned();
                out.insert(name, std::fs::read(&path).expect("an IR file"));
            }
        }
    }
    out
}

/// Compiles the Scala files of `tests/jvm/<name>` with scivolo-js from the repository root, as
/// dotty compiled them, into `tmp/js-test/<name>`.
fn compile(name: &str) -> Result<PathBuf, String> {
    let dir = Path::new("tests/jvm").join(name);
    let mut sources: Vec<PathBuf> = std::fs::read_dir(root().join(&dir))
        .expect("a test directory")
        .map(|e| dir.join(e.expect("a directory entry").file_name()))
        .filter(|p| p.extension().is_some_and(|x| x == "scala"))
        .collect();
    sources.sort();
    let out = Path::new("tmp/js-test").join(name);
    let _ = std::fs::remove_dir_all(root().join(&out));
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-js"))
        .current_dir(root())
        .arg("-d")
        .arg(&out)
        .args(&sources)
        .output()
        .expect("running scivolo-js");
    match run.status.success() {
        true => Ok(root().join(out)),
        false => Err(String::from_utf8_lossy(&run.stderr).into_owned()),
    }
}

/// Reads class `bytes` with its trailing static forwarders sorted by name.
fn normalized(bytes: &[u8]) -> ClassDef {
    let mut class = sjsir::deserialize(bytes).expect("an IR file");
    let forwarder = |m: &sjsir::MethodDef| {
        m.flags.namespace() == Some(MemberNamespace::PublicStatic) && m.version == Version::Unversioned
    };
    let start = class.methods.len() - class.methods.iter().rev().take_while(|m| forwarder(m)).count();
    class.methods[start..].sort_by_cached_key(|m| m.name.name.display());
    class
}

/// Prints the lines around the first difference of the debug forms of `ours` and `dottys`.
fn first_difference(ours: &impl std::fmt::Debug, dottys: &impl std::fmt::Debug) -> String {
    let (ours, dottys) = (format!("{ours:#?}"), format!("{dottys:#?}"));
    let (ours, dottys): (Vec<&str>, Vec<&str>) = (ours.lines().collect(), dottys.lines().collect());
    let at = ours.iter().zip(&dottys).take_while(|(a, b)| a == b).count();
    let window = |lines: &[&str]| {
        let from = at.saturating_sub(CONTEXT_LINES);
        lines[from..(at + CONTEXT_LINES).min(lines.len())].join("\n")
    };
    format!("--- ours, line {at}:\n{}\n--- dotty's:\n{}", window(&ours), window(&dottys))
}

/// Describes how class `ours` differs from `dottys`, if it does.
fn class_difference(ours: &ClassDef, dottys: &ClassDef) -> Option<String> {
    if ours == dottys {
        return None;
    }
    let methods = ours.methods.iter().zip(&dottys.methods);
    if let Some((a, b)) = methods.into_iter().find(|(a, b)| a != b) {
        return Some(format!("method {}:\n{}", b.name.name.display(), first_difference(a, b)));
    }
    let (mut a, mut b) = (ours.clone(), dottys.clone());
    let names = |c: &ClassDef| c.methods.iter().map(|m| m.name.name.display()).collect::<Vec<_>>();
    let methods = format!("methods {:?}, dotty's {:?}", names(ours), names(dottys));
    (a.methods, b.methods) = (Vec::new(), Vec::new());
    Some(format!("{methods}\n{}", first_difference(&a, &b)))
}

/// Describes how the IR scivolo-js writes for program `name` differs from dotty's.
fn difference(name: &str) -> Option<String> {
    let expected = sjsir_files(&root().join("tests/js").join(name).join("sjsir"));
    let out = match compile(name) {
        Ok(out) => out,
        Err(e) => return Some(format!("{name}: refused: {e}")),
    };
    let actual = sjsir_files(&out);
    let (ours, dottys): (Vec<&String>, Vec<&String>) = (actual.keys().collect(), expected.keys().collect());
    if ours != dottys {
        return Some(format!("{name}: files {ours:?}, dotty's {dottys:?}"));
    }
    let mut report = Vec::new();
    for (file, bytes) in &expected {
        if actual[file] == *bytes {
            continue;
        }
        if let Some(d) = class_difference(&normalized(&actual[file]), &normalized(bytes)) {
            report.push(format!("{name}/{file}: {d}"));
            break;
        }
    }
    (!report.is_empty()).then(|| report.join("\n\n"))
}

#[test]
fn programs_compile_to_dottys_scala_js_ir() {
    let mut names: Vec<String> = std::fs::read_dir(root().join("tests/js"))
        .expect("tests/js")
        .map(|e| e.expect("a directory entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let failures: Vec<String> = names.iter().filter_map(|n| difference(n)).collect();
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
