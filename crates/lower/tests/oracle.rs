//! The lowering's NIR against Scala Native's for the same sources (ADR 0010): the same
//! files, each with the same classes and fields in order, the same methods in any order, with the
//! same instructions and positions and the same local names, scopes and variable slots in any
//! order.

mod nir_text;

use nir_text::difference;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use syntax::config::Config;
use syntax::source::SourceFile;
use tasty::Universe;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn programs_lower_as_scala_native_compiles_them() {
    let jars = typer::dump::library_jars(&root().join("ref/libs"));
    if !jars[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return;
    }
    let dir = root().join("tests/programs");
    let denied = std::fs::read_to_string(dir.join("not-lowered.txt")).unwrap();
    let denied: Vec<&str> =
        denied.lines().filter_map(|l| l.strip_prefix("nir ")?.split(' ').next()).collect();
    let programs: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap())
        .filter(|e| e.file_type().unwrap().is_dir())
        .map(|e| e.file_name().into_string().unwrap())
        .collect();
    let unchecked = std::fs::read_to_string(dir.join("unchecked-trees.txt")).unwrap();
    let unchecked: Vec<&str> =
        unchecked.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split(' ').next()).collect();
    let failures = Mutex::new(Vec::new());

    in_parallel(&programs, |program| {
        let left_out = denied.contains(&program.as_str());
        let checked = !unchecked.contains(&program.as_str());
        let differing: Vec<&str> =
            denied.iter().filter_map(|d| d.strip_prefix(program.as_str())?.strip_prefix('/')).collect();
        match lowers_as_scala_native(&jars, &dir.join(program), program, (checked, &differing)) {
            Err(e) if !left_out => failures.lock().unwrap().push(format!("{program}: {e}")),
            Ok(()) if left_out => {
                let passes = format!("{program}: passes, but not-lowered.txt leaves it out of `nir`");
                failures.lock().unwrap().push(passes);
            }
            _ => {}
        }
        if !checked && !left_out && passes_tree_check(&jars, &dir.join(program), program) {
            let passes = format!("{program}: passes the tree checker, but unchecked-trees.txt leaves it out");
            failures.lock().unwrap().push(passes);
        }
    });

    let failures = failures.into_inner().unwrap();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Runs `check` on each of `items`, on as many threads as there are cores.
fn in_parallel<T: Sync>(items: &[T], check: impl Fn(&T) + Sync) {
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(items.len());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                while let Some(item) = items.get(next.fetch_add(1, Ordering::Relaxed)) {
                    check(item);
                }
            });
        }
    });
}

#[test]
fn programs_against_a_library_jar_lower_as_scala_native_compiles_them() {
    let jars = typer::dump::library_jars(&root().join("ref/libs"));
    if !jars[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return;
    }
    let mut failures = Vec::new();
    for program in ["superlib", "bridgelib", "traitlib", "exportlib", "mixinannotlib"] {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(program);
        let jars = [&jars[..], &[dir.join("lib/lib.jar")]].concat();
        let checked = !UNCHECKED_LIBRARY_PROGRAMS.contains(&program);
        if let Err(e) = lowers_as_scala_native(&jars, &dir, program, (checked, &[])) {
            failures.push(format!("{program}: {e}"));
        }
        if !checked && passes_tree_check(&jars, &dir, program) {
            failures
                .push(format!("{program}: passes the tree checker, but is in UNCHECKED_LIBRARY_PROGRAMS"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The programs against a library jar lowered without the tree checker: `traitlib` (#669, #671).
const UNCHECKED_LIBRARY_PROGRAMS: [&str; 1] = ["traitlib"];

/// Lowers `program`.scala in `dir`, seeing the TASTy of `jars`, with the options of its directives
/// and, if `checked`, the tree checker (`Config::check_trees`).
fn lowered(
    jars: &[PathBuf],
    dir: &Path,
    program: &str,
    checked: bool,
) -> Result<Vec<lower::NirFile>, String> {
    let mut u = Universe::open(jars).unwrap();
    let file = format!("{program}.scala");
    let text = std::fs::read_to_string(dir.join(&file)).unwrap();
    let options = lower::directives::directives(&text, "3.9.0").unwrap().options;
    let cfg = Config { check_trees: checked, ..Config::from_options(&options) };
    let compiled = lower::compile_with(&mut u, &SourceFile::new(file, text.clone()), cfg, None);
    compiled.map(|(files, _)| files).map_err(|e| format!("{e:?}"))
}

/// Whether `program`.scala in `dir` lowers under the tree checker without a finding of the checker.
fn passes_tree_check(jars: &[PathBuf], dir: &Path, program: &str) -> bool {
    lowered(jars, dir, program, true).is_ok()
}

/// Checks that `program`.scala in `dir`, seeing the TASTy of `jars`, lowers into the NIR files
/// beside it, its trees checked if `checked`, but for the classes `differing`, whose NIR must differ;
/// returns what is wrong otherwise.
fn lowers_as_scala_native(
    jars: &[PathBuf],
    dir: &Path,
    program: &str,
    (checked, differing): (bool, &[&str]),
) -> Result<(), String> {
    let files = lowered(jars, dir, program, checked)?;
    let mut ours: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
    ours.sort_unstable();
    let mut theirs = nir_names(dir, "");
    theirs.sort_unstable();
    if ours != theirs {
        return Err(format!("files {ours:?}, Scala Native's {theirs:?}"));
    }
    if let Some(class) = differing.iter().find(|c| !ours.contains(c)) {
        return Err(format!("no class {class}, but not-lowered.txt leaves it out"));
    }
    for f in &files {
        let reference = std::fs::read(dir.join(format!("{}.nir", f.name.replace('.', "/")))).unwrap();
        match (difference(&f.bytes, &reference, &[]), differing.contains(&f.name.as_str())) {
            (Some(d), false) => return Err(format!("{}\n{d}", f.name)),
            (None, true) => return Err(format!("{}: the same, but not-lowered.txt leaves it out", f.name)),
            _ => {}
        }
    }
    Ok(())
}

/// The top-level names of the `.nir` files under `dir`, those in package directories prefixed by
/// their package and `prefix`.
fn nir_names(dir: &Path, prefix: &str) -> Vec<String> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap() {
        let e = e.unwrap();
        let name = e.file_name().to_string_lossy().into_owned();
        if e.file_type().unwrap().is_dir() {
            out.extend(nir_names(&e.path(), &format!("{prefix}{name}.")));
        } else if let Some(top) = name.strip_suffix(".nir") {
            out.push(format!("{prefix}{top}"));
        }
    }
    out
}
