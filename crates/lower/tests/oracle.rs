//! The lowering's NIR against Scala Native's for the same sources (research 10 §5): the same
//! files, each with the same classes and fields in order, the same methods in any order, with the
//! same instructions and positions and the same local names, scopes and variable slots in any
//! order.

mod nir_text;

use nir_text::difference;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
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
    let programs = std::fs::read_to_string(root().join("tests/programs/lowered.txt")).unwrap();
    let programs: Vec<&str> = programs.lines().filter(|p| !p.is_empty()).collect();
    in_parallel(&programs, |program| {
        lowers_as_scala_native(&jars, &root().join("tests/programs").join(program), program)
    });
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
    for program in ["superlib", "bridgelib", "traitlib", "exportlib", "mixinannotlib"] {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(program);
        lowers_as_scala_native(&[&jars[..], &[dir.join("lib/lib.jar")]].concat(), &dir, program);
    }
}

/// Asserts that `program`.scala in `dir`, seeing the TASTy of `jars`, lowers into the NIR files
/// beside it.
fn lowers_as_scala_native(jars: &[PathBuf], dir: &Path, program: &str) {
    let mut u = Universe::open(jars).unwrap();
    let file = format!("{program}.scala");
    let text = std::fs::read_to_string(dir.join(&file)).unwrap();
    let options = lower::directives::directives(&text, "3.9.0").unwrap().options;
    let files = lower::compile(&mut u, &SourceFile::new(file, text.clone()), &options).unwrap();
    let mut ours: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
    ours.sort_unstable();
    let mut theirs = nir_names(dir, "");
    theirs.sort_unstable();
    assert_eq!(ours, theirs, "{program}: files");
    for f in &files {
        let reference = std::fs::read(dir.join(format!("{}.nir", f.name.replace('.', "/")))).unwrap();
        if let Some(d) = difference(&f.bytes, &reference, &[]) {
            panic!("{program}: {}\n{d}", f.name);
        }
    }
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
