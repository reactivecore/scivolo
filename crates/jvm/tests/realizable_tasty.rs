//! Concrete classes with a type member of a trait read from TASTy whose bounds conflict.

use std::path::Path;
use std::process::{Command, Output};

/// `f` takes an `A` for a `B` by the bounds of `M`.
const LIB: &str = "trait P[A, B] { type M >: A <: B; def a: A; def f: B = { val m: M = a; m } }\n";

/// The bounds of `M` conflict seen from the first class, not from the others.
const REFUSED: &str = "class R[A, B](val a: A) extends P[A, B]\n";
const ACCEPTED: &str = "class S(val a: Int) extends P[Int, Any]\n\
                        class T[A <: B, B](val a: A) extends P[A, B]\n\
                        class U[A](val a: A) extends P[A, Any] { type M = A }\n";

fn compile(dir: &Path, name: &str, code: &str) -> Output {
    let source = dir.join(format!("{name}.scala"));
    std::fs::write(&source, code).expect("a source file");
    Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .arg("--cp")
        .arg(dir.join("lib"))
        .arg("-d")
        .arg(dir.join(name))
        .arg(&source)
        .output()
        .expect("running scivolo-jvm")
}

#[test]
fn conflicting_bounds_of_members_from_tasty_are_refused() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmp/jvm-test/realizable");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");

    for (name, code) in [("lib", LIB), ("accepted", ACCEPTED)] {
        let run = compile(&dir, name, code);
        assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    }

    let run = compile(&dir, "refused", REFUSED);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success(), "accepted: {REFUSED}");
    assert!(stderr.contains("has a member M with possibly conflicting bounds A <: ... <: B"), "{stderr}");
}
