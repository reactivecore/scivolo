//! scivolo-aot -d's SemanticDB files beside the NIR against dotty's with Scala Native, which are
//! those it writes for the JVM (tests/semanticdb/expected).

use std::process::Command;
use testprograms::{assert_dotty_semanticdb, repository, semanticdb_sources};

/// The sources of tests/semanticdb whose SemanticDB names library symbols unlike dotty's.
// Temporary until #853 (Java statics and absent modules in scivolo-aot's library image).
const DIFFERING: [&str; 2] = ["tests/semanticdb/AbsentModules.scala", "tests/semanticdb/Symbols.scala"];

#[test]
fn semanticdb_files_are_dotty_s_beside_the_nir() {
    let root = repository().canonicalize().unwrap();
    let out = root.join("tmp/aot-test/semanticdb");
    let _ = std::fs::remove_dir_all(&out);
    let options = out.join("options/Options.scala");
    std::fs::create_dir_all(options.parent().unwrap()).unwrap();
    std::fs::write(&options, "//> using options -Xsemanticdb -semanticdb-text\n").unwrap();
    let mut sources = semanticdb_sources();
    sources.retain(|s| !DIFFERING.contains(&s.as_str()));
    let classes = out.join("classes");
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-aot"))
        .current_dir(&root)
        .arg("-d")
        .arg(&classes)
        .args(&sources)
        .arg(&options)
        .output()
        .expect("running scivolo-aot");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert!(classes.join("hello/Hello$.nir").is_file(), "no NIR in {classes:?}");
    assert_dotty_semanticdb(&classes, &sources);
}
