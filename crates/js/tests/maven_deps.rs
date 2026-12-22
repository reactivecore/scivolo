//! scivolo-js compiling and linking tests/aot/Lh24upickle with upickle for Scala.js from Maven,
//! fetched with `--dep`; skipped outside CI when scivolo-fetch, the linker, the Scala.js
//! libraries or node are missing.

use libs::deps::{Libraries, Platform};
use std::path::Path;
use std::process::Command;

/// The program, its output and the library it is linked with.
const NAME: &str = "Lh24upickle";
const DEP: &str = "com.lihaoyi::upickle:4.4.3";

#[test]
fn a_dep_from_maven_is_linked_and_runs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let wanted = Libraries { deps: vec![DEP.to_owned()], repositories: Vec::new() };
    let node = Command::new("node").arg("--version").output().is_ok_and(|o| o.status.success());
    let missing =
        match (libs::deps::fetch(&wanted, Platform::Js), jsgen::link::linker(), libs::scala_js_jars()) {
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => Some(e),
            _ => (!node).then(|| "no node".to_owned()),
        };
    if let Some(e) = missing {
        assert!(std::env::var_os("CI").is_none(), "{e}");
        return eprintln!("skipped: {e}");
    }
    let dir = root.join("tests/aot").join(NAME);
    let out = root.join("tmp/js-test/maven-deps");
    let _ = std::fs::remove_dir_all(&out);
    let compiled = Command::new(env!("CARGO_BIN_EXE_scivolo-js"))
        .args(["--dep", DEP, "--link", "fast", "-d"])
        .arg(&out)
        .arg(dir.join(format!("{NAME}.scala")))
        .output()
        .expect("running scivolo-js");
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));

    let run = Command::new("node").arg(out.join("main.js")).output().expect("running node");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let check = std::fs::read_to_string(dir.join(format!("{NAME}.check"))).expect("a .check file");
    assert_eq!(String::from_utf8_lossy(&run.stdout), check);
}
