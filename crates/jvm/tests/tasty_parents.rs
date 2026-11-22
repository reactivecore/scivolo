//! tests/jvm/aliasparents: a program compiled against the TASTy of a library whose classes
//! extend an alias of an applied class, as `untpd.Leaf extends Tree(src)`.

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

#[test]
fn classes_read_from_tasty_extend_aliases_of_applied_classes() {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: skipped");
        return;
    }
    let dir = root().join("tests/jvm/aliasparents");
    let out = root().join("tmp/jvm-test/aliasparents");
    let _ = std::fs::remove_dir_all(&out);
    let (lib, user) = (out.join("lib"), out.join("user"));
    scivolo(None, &lib, &dir.join("lib/lib.scala"));
    scivolo(Some(&lib), &user, &dir.join("aliasparents.scala"));

    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}:{}", user.display(), lib.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "Aliasparents"]).output();
    let run = run.expect("running java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let check = std::fs::read_to_string(dir.join("aliasparents.check")).expect("a .check file");
    assert_eq!(String::from_utf8_lossy(&run.stdout), check);
}
