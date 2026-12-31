//! Programs of tests/jvm compiled after their lib.scala, whose classes are then read from TASTy:
//! type members stand for the same as in one compilation.

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn members_of_unions_are_the_same_for_classes_from_tasty() {
    compiles_after_its_library("unionmembers");
}

#[test]
fn members_of_values_are_the_same_for_inline_methods_from_tasty() {
    compiles_after_its_library("librarymembers");
}

#[test]
fn higher_kinded_and_dependent_members_are_the_same_from_tasty() {
    compiles_after_its_library("librarykinds");
}

#[test]
fn givens_refinements_and_opaque_types_are_the_same_from_tasty() {
    compiles_after_its_library("librarygivens");
}

#[test]
fn capture_sets_are_the_same_from_tasty() {
    compiles_after_its_library("librarycaptures");
}

fn compiles_after_its_library(program: &str) {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let out = root().join("tmp/jvm-test/after-library").join(program);
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).expect("a test directory");
    let sources = root().join("tests/jvm").join(program);

    for file in ["lib.scala", &format!("{program}.scala")] {
        let run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
            .current_dir(root())
            .arg("--cp")
            .arg(&out)
            .arg("-d")
            .arg(&out)
            .arg(sources.join(file))
            .output()
            .expect("running scivolo-jvm");
        assert!(run.status.success(), "{file}: {}", String::from_utf8_lossy(&run.stderr));
    }

    let classpath = [out, root().join("ref/libs/scala-library-3.9.0.jar")];
    let classpath = std::env::join_paths(classpath).expect("a class path");
    let run = Command::new("java").arg("-cp").arg(classpath).arg(program).output().expect("running java");
    let expected = std::fs::read_to_string(sources.join(format!("{program}.check"))).expect("a .check file");
    assert_eq!(String::from_utf8_lossy(&run.stdout), expected, "{}", String::from_utf8_lossy(&run.stderr));
}
