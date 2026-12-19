//! Links the C libraries `@link`s name, built from `tests/aot/linked/linked.c`.

use crate::{build_with, output, run_bin, timeout};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The libraries the reached definitions of `linked.scala` name.
const LIBRARIES: [&str; 6] = [
    "scivoloancestor",
    "scivolobase",
    "scivolofunction",
    "scivolomethod",
    "scivolovariable",
    "scivolovariadic",
];

fn sources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/aot/linked")
}

/// An empty directory for the test `name`.
fn empty_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("aot-linked").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the test's directory");
    dir
}

/// Builds the static libraries of `linked.c` into `dir`.
fn build_libraries(dir: &Path) {
    for name in LIBRARIES {
        let object = dir.join(format!("{name}.o"));
        let mut cc = Command::new("cc");
        build_with(cc.arg("-c").arg(format!("-D{name}")).arg(sources().join("linked.c")), &object, timeout());
        let mut ar = Command::new("ar");
        let out = output(ar.arg("rcs").arg(dir.join(format!("lib{name}.a"))).arg(&object), "ar", timeout());
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    }
}

/// Checks the output of the executable built in `dir` from `source` with `args`.
fn check_linked(dir: &Path, source: &Path, args: &[&str]) {
    let bin = dir.join("linked");
    build_with(Command::new(env!("CARGO_BIN_EXE_scivolo-aot")).args(args).arg(source), &bin, timeout());
    let expected = std::fs::read_to_string(sources().join("linked.check")).expect("the .check file");
    assert_eq!(run_bin(&bin, &[]), expected);
}

#[test]
fn libraries_are_found_through_the_option() {
    let dir = empty_dir("option");
    build_libraries(&dir);
    let option = format!("-L{}", dir.display());
    check_linked(&dir, &sources().join("linked.scala"), &["--native-linking", &option]);
}

/// The method with the `@link` of `scivolomethod` is inlined in release mode.
#[test]
fn libraries_of_inlined_methods_are_linked() {
    let dir = empty_dir("release");
    build_libraries(&dir);
    let option = format!("-L{}", dir.display());
    let args = ["--mode", "release-full", "--native-linking", &option];
    check_linked(&dir, &sources().join("linked.scala"), &args);
}

#[test]
fn libraries_are_found_through_the_directive() {
    let dir = empty_dir("directive");
    build_libraries(&dir);
    let text = std::fs::read_to_string(sources().join("linked.scala")).expect("linked.scala");
    let source = dir.join("linked.scala");
    let directive = format!("//> using nativeLinking \"-L{}\"\n", dir.display());
    std::fs::write(&source, directive + &text).expect("the copy of linked.scala");
    check_linked(&dir, &source, &[]);
}

#[test]
fn a_missing_library_is_named() {
    let mut compile = Command::new(env!("CARGO_BIN_EXE_scivolo-aot"));
    compile.arg(sources().join("linked.scala")).arg("-o").arg(empty_dir("missing").join("linked"));
    let out = output(&mut compile, "compile", timeout());
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    let (error, messages) = stderr.split_once('\n').expect("an error and the linker's output");
    let expected =
        "scivolo-aot: cannot link library `scivoloancestor` (@link(\"scivoloancestor\") of Linking); ";
    assert!(error.starts_with(expected) && messages.contains("scivoloancestor"), "{stderr}");
    assert!(!messages.contains("Undefined symbols") && !messages.contains("undefined reference"), "{stderr}");
}
