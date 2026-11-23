//! Programs of tests/jvm/`name` compiled against the TASTy of their library `lib/lib.scala`.

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scivolo(classpath: Option<&Path>, out: &Path, source: &Path) {
    let mut run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    if let Some(classpath) = classpath {
        run.arg("--cp").arg(classpath);
    }
    let run = run.arg("-d").arg(out).arg(source).output().expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}

/// Compiles tests/jvm/`name`'s library, then its program against the library's TASTy, and runs
/// `main` on `java -Xverify:all` when that is on the PATH, comparing with its `.check`.
fn runs_against_library(name: &str, main: &str) {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let dir = root().join("tests/jvm").join(name);
    let out = root().join("tmp/jvm-test").join(name);
    let _ = std::fs::remove_dir_all(&out);
    let (lib, user) = (out.join("lib"), out.join("user"));
    scivolo(None, &lib, &dir.join("lib/lib.scala"));
    scivolo(Some(&lib), &user, &dir.join(format!("{name}.scala")));

    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", user.display(), lib.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, main]).output();
    let run = run.expect("running java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let check = std::fs::read_to_string(dir.join(format!("{name}.check"))).expect("a .check file");
    assert_eq!(String::from_utf8_lossy(&run.stdout), check);
}

#[test]
fn classes_read_from_tasty_extend_aliases_of_applied_classes() {
    runs_against_library("aliasparents", "Aliasparents");
}

#[test]
fn overrides_match_members_of_self_types_and_higher_kinded_bounds_read_from_tasty() {
    runs_against_library("selftypeoverrides", "Selftypeoverrides");
}
