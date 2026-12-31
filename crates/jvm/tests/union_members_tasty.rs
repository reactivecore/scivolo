//! Type members of union values, given by classes read from the TASTy of
//! tests/jvm/unionmembers/lib.scala: they stand for the same as in one compilation.

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn members_of_unions_are_the_same_for_classes_from_tasty() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let out = root().join("tmp/jvm-test/union-members");
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).expect("a test directory");
    let sources = root().join("tests/jvm/unionmembers");

    for file in ["lib.scala", "unionmembers.scala"] {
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
    let run =
        Command::new("java").arg("-cp").arg(classpath).arg("unionmembers").output().expect("running java");
    let expected = std::fs::read_to_string(sources.join("unionmembers.check")).expect("a .check file");
    assert_eq!(String::from_utf8_lossy(&run.stdout), expected, "{}", String::from_utf8_lossy(&run.stderr));
}
