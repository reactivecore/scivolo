//! scivolo-jvm compiling tests/aot/Lh24upickle against upickle from Maven, fetched with `--dep`;
//! skipped outside CI when scivolo-fetch cannot provide it or there is no java.

use libs::deps::{Libraries, Platform};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The program, its output and the library it is compiled against.
const NAME: &str = "Lh24upickle";
const DEP: &str = "com.lihaoyi::upickle:4.4.3";

#[test]
fn a_dep_from_maven_is_compiled_against_and_runs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let wanted = Libraries { deps: vec![DEP.to_owned()], repositories: Vec::new() };
    let jars = match libs::deps::fetch(&wanted, Platform::Jvm) {
        Err(e) if std::env::var_os("CI").is_none() => return eprintln!("skipped: {e}"),
        fetched => fetched.expect("upickle's jars"),
    };
    if Command::new("java").arg("-version").output().is_err() {
        return eprintln!("no java on the PATH: skipped");
    }
    let dir = root.join("tests/aot").join(NAME);
    let out = root.join("tmp/jvm-test/maven-deps");
    let _ = std::fs::remove_dir_all(&out);
    let compiled = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .args(["--dep", DEP, "-d"])
        .arg(&out)
        .arg(dir.join(format!("{NAME}.scala")))
        .output()
        .expect("running scivolo-jvm");
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));

    let mut classpath: Vec<PathBuf> = vec![out, libs::scala_library().expect("Scala's library")];
    classpath.extend(jars);
    let classpath = std::env::join_paths(classpath).expect("a class path");
    let run = Command::new("java").arg("-cp").arg(classpath).arg("run").output().expect("running java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let check = std::fs::read_to_string(dir.join(format!("{NAME}.check"))).expect("a .check file");
    assert_eq!(String::from_utf8_lossy(&run.stdout), check);
}
