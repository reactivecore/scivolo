//! scivolo-js's SemanticDB files against dotty's for Scala.js, which are those it writes for the
//! JVM (tests/semanticdb/expected).

use std::process::Command;
use testprograms::{assert_dotty_semanticdb, repository, semanticdb_sources};

#[test]
fn semanticdb_files_are_dotty_s() {
    let root = repository().canonicalize().unwrap();
    let out = root.join("tmp/js-test/semanticdb");
    let _ = std::fs::remove_dir_all(&out);
    let sources = semanticdb_sources();
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-js"))
        .current_dir(&root)
        .args(
            ["-Xsemanticdb", "-semanticdb-text", "-sourceroot", "."].map(|o| format!("--scalac-option={o}")),
        )
        .arg("-d")
        .arg(&out)
        .args(&sources)
        .output()
        .expect("running scivolo-js");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_dotty_semanticdb(&out, &sources);
}
