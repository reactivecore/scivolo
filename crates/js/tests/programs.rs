//! Compiles each program that `tests/js/<name>/sjsir` holds dotty's Scala.js IR of, its Scala files
//! those of `tests/js/<name>`, else of `tests/jvm/<name>`, with scivolo-js and requires dotty's
//! `.sjsir` files: the same files with the same bytes, but for the order of the static forwarders,
//! which dotty takes from a hash set of member names. Links each with scala-js-ld and runs it under
//! node against its `.check`. Requires the programs of `tests/js/refused` refused.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use sjsir::{ClassDef, MemberNamespace, MethodDef, Tree, TreeKind};

/// The lines of context around the first difference of two printed members.
const CONTEXT_LINES: usize = 12;
/// The Scala.js libraries a program links with, in `ref/libs`.
const SCALA_JS_LIBRARIES: [&str; 3] =
    ["scalajs-javalib-1.22.0.jar", "scalajs-library_2.13-1.22.0.jar", "scalajs-scalalib_2.13-3.9.0.jar"];
/// The IR name of the method a program runs.
const MAIN_METHOD: &str = "main;[Ljava.lang.String;V";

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

/// Lists the Scala files of directory `dir`, a path from the repository root.
fn scala_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(root().join(dir)) else { return Vec::new() };
    let mut out: Vec<PathBuf> = entries
        .map(|e| dir.join(e.expect("a directory entry").file_name()))
        .filter(|p| p.extension().is_some_and(|x| x == "scala"))
        .collect();
    out.sort();
    out
}

/// Lists the Scala files of program `name`: those of `tests/js/<name>`, else of `tests/jvm/<name>`.
fn sources(name: &str) -> Vec<PathBuf> {
    let own = scala_files(&Path::new("tests/js").join(name));
    if own.is_empty() { scala_files(&Path::new("tests/jvm").join(name)) } else { own }
}

/// Compiles `sources` with scivolo-js from the repository root, as dotty compiled them, into
/// `tmp/js-test/<out>`.
fn compile(sources: &[PathBuf], out: &str) -> Result<PathBuf, String> {
    let out = Path::new("tmp/js-test").join(out);
    let _ = std::fs::remove_dir_all(root().join(&out));
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-js"))
        .current_dir(root())
        .arg("-d")
        .arg(&out)
        .args(sources)
        .output()
        .expect("running scivolo-js");
    match run.status.success() {
        true => Ok(root().join(out)),
        false => Err(String::from_utf8_lossy(&run.stderr).into_owned()),
    }
}

/// Tells whether `m` is a static forwarder: a public static method calling a method of an object.
fn is_forwarder(m: &MethodDef) -> bool {
    let calls_object = matches!(
        &m.body,
        Some(Tree { kind: TreeKind::Apply { receiver, .. }, .. })
            if matches!(receiver.kind, TreeKind::LoadModule(_))
    );
    m.flags.namespace() == Some(MemberNamespace::PublicStatic) && calls_object
}

/// Reads class `bytes` with its trailing static forwarders sorted by name.
fn normalized(bytes: &[u8]) -> ClassDef {
    let mut class = sjsir::deserialize(bytes).expect("an IR file");
    let start = class.methods.len() - class.methods.iter().rev().take_while(|m| is_forwarder(m)).count();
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
fn ir_difference(name: &str) -> Option<String> {
    let expected = sjsir_files(&root().join("tests/js").join(name).join("sjsir"));
    let out = match compile(&sources(name), name) {
        Ok(out) => out,
        Err(e) => return Some(format!("{name}: refused: {e}")),
    };
    let actual = sjsir_files(&out);
    let (ours, dottys): (Vec<&String>, Vec<&String>) = (actual.keys().collect(), expected.keys().collect());
    if ours != dottys {
        return Some(format!("{name}: files {ours:?}, dotty's {dottys:?}"));
    }
    for (file, bytes) in &expected {
        if actual[file] != *bytes
            && let Some(d) = class_difference(&normalized(&actual[file]), &normalized(bytes))
        {
            return Some(format!("{name}/{file}: {d}"));
        }
    }
    None
}

/// Lists the programs `tests/js` holds dotty's IR of.
fn programs() -> Vec<String> {
    let entries = std::fs::read_dir(root().join("tests/js")).expect("tests/js");
    let mut names: Vec<String> = entries
        .map(|e| e.expect("a directory entry").path())
        .filter(|p| p.join("sjsir").is_dir())
        .map(|p| p.file_name().expect("a name").to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn programs_compile_to_dottys_scala_js_ir() {
    let failures: Vec<String> = programs().iter().filter_map(|n| ir_difference(n)).collect();
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn programs_beyond_scala_js_support_are_refused() {
    let dir = Path::new("tests/js/refused");
    for source in scala_files(dir) {
        let name = source.file_stem().expect("a file name").to_string_lossy().into_owned();
        let compiled = compile(std::slice::from_ref(&source), &format!("refused-{name}"));
        assert!(compiled.is_err(), "{name} compiled");
    }
}

/// Finds the class with the static `main` method of program output `out` (the class of the
/// forwarders of the object defining it).
fn main_class(out: &Path) -> Option<String> {
    let classes = sjsir_files(out).into_values().map(|b| sjsir::deserialize(&b).expect("an IR file"));
    let mut mains = classes.filter(|c| {
        c.methods.iter().any(|m| {
            m.flags.namespace() == Some(MemberNamespace::PublicStatic) && m.name.name.display() == MAIN_METHOD
        })
    });
    mains.next().map(|c| c.name.name.as_str().to_owned())
}

/// Determines the expected output of program `name`: `tests/js/<name>/<name>.check`, where
/// Scala.js prints otherwise, else the JVM's.
fn check_file(name: &str) -> PathBuf {
    let own = root().join("tests/js").join(name).join(format!("{name}.check"));
    if own.exists() { own } else { root().join("tests/jvm").join(name).join(format!("{name}.check")) }
}

/// Determines the path of scala-js-ld, as `scripts/fetch-scala-js-ld.sh` prints it.
fn linker() -> Option<PathBuf> {
    let run = Command::new(root().join("scripts/fetch-scala-js-ld.sh")).output().ok()?;
    let path = PathBuf::from(String::from_utf8_lossy(&run.stdout).trim());
    (run.status.success() && path.exists()).then_some(path)
}

/// Links program `name`'s IR in `out` with scala-js-ld `ld`, runs it under node and describes how
/// its output differs from its `.check`, if it does.
fn run_difference(ld: &Path, name: &str, out: &Path) -> Option<String> {
    let Some(main) = main_class(out) else { return Some(format!("{name}: no main method")) };
    let js = root().join("tmp/js-test/run").join(name);
    let _ = std::fs::remove_dir_all(&js);
    std::fs::create_dir_all(&js).expect("the output directory");
    let libs = SCALA_JS_LIBRARIES.map(|l| root().join("ref/libs").join(l));
    let link = Command::new(ld)
        .args(["-q", "-c", "--noStdlib", "-n", "-z"])
        .arg(&js)
        .args(["-mm", &format!("{main}.main")])
        .arg(out)
        .args(&libs)
        .output()
        .expect("running scala-js-ld");
    if !link.status.success() {
        return Some(format!("{name}: linking failed: {}", String::from_utf8_lossy(&link.stderr)));
    }
    let run = Command::new("node").arg(js.join("main.js")).output().expect("running node");
    let printed = String::from_utf8_lossy(&run.stdout);
    let expected = std::fs::read_to_string(check_file(name)).expect("a .check file");
    (printed != expected).then(|| format!("{name}: printed\n{printed}expected\n{expected}"))
}

#[test]
fn programs_run_as_dottys_under_node() {
    let libs = SCALA_JS_LIBRARIES.iter().all(|l| root().join("ref/libs").join(l).exists());
    let node = Command::new("node").arg("--version").output().is_ok_and(|o| o.status.success());
    let ld = linker();
    let Some(ld) = ld.filter(|_| libs && node) else {
        assert!(std::env::var_os("CI").is_none(), "scala-js-ld, node or the Scala.js libraries missing");
        eprintln!("scala-js-ld, node or the Scala.js libraries missing: skipped");
        return;
    };
    let mut failures = Vec::new();
    for name in programs() {
        match compile(&sources(&name), &format!("run-ir/{name}")) {
            Ok(out) => failures.extend(run_difference(&ld, &name, &out)),
            Err(e) => failures.push(format!("{name}: refused: {e}")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
