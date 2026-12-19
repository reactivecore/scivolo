//! Links a program that names a class the classpath lacks in a method it does not call.

use crate::{build_with, output, run_bin, timeout};
use std::path::Path;
use std::process::Command;

#[test]
fn a_method_naming_a_missing_class_stops_the_program_only_when_called() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/aot/optional/optional.scala");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("aot-optional");
    let _ = std::fs::remove_dir_all(&dir);
    let classes = dir.join("classes");
    std::fs::create_dir_all(&classes).expect("the test's directory");
    let aot = || Command::new(env!("CARGO_BIN_EXE_scivolo-aot"));
    let compiled = output(aot().arg("-d").arg(&classes).arg(&source), "compile", timeout());
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    std::fs::remove_file(classes.join("Absent.nir")).expect("the class to delete");

    for mode in ["debug", "release-size", "release-fast", "release-full"] {
        let bin = dir.join(mode);
        let mut link = aot();
        link.args(["--mode", mode, "--main", "optional", "--cp"]).arg(&classes);
        build_with(&mut link, &bin, timeout());
        assert_eq!(run_bin(&bin, &[]), "start\nplain text\n", "{mode}");
    }
}
