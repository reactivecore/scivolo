//! Links `tests/aot/exports/exports.c`, which calls the functions `exports.scala` exports, and
//! refuses the C names of `tests/aot/exportclashes` that clash, the exports Scala Native refuses
//! there and its C signatures that cannot pass.

use crate::{build_with, output, run_bin, timeout};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// An empty directory for the test `name`.
fn empty_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("aot-exports").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the test's directory");
    dir
}

/// `@exported` functions, with and without a C name, are called by their C names from Scala, from
/// C and from a thread C created; one loads its object. The output is Scala Native's with
/// `twice(21)` for `c.again(21)`, which it does not link (`docs/upstream-bugs.md`, 87).
#[test]
fn exported_functions_are_called_by_their_c_names() {
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/aot/exports");
    let dir = empty_dir("calls");
    let object = dir.join("exports.o");
    build_with(Command::new("cc").arg("-c").arg(sources.join("exports.c")), &object, timeout());

    let bin = dir.join("exports");
    let mut compile = Command::new(env!("CARGO_BIN_EXE_scivolo-aot"));
    compile.arg("--native-linking").arg(&object).args(["--main", "exports"]).arg(&sources);
    build_with(&mut compile, &bin, timeout());
    let expected = std::fs::read_to_string(sources.join("exports.check")).expect("the .check file");
    assert_eq!(run_bin(&bin, &[]), expected);
}

/// The `@exportAccessors` getters and setters of `tests/aot/exportaccessors`, with given and
/// default C names, are called from C; a `val` has no setter. The output is Scala Native's.
#[test]
fn exported_accessors_are_called_by_their_c_names() {
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/aot/exportaccessors");
    let dir = empty_dir("accessors");
    let object = dir.join("exportaccessors.o");
    let c = sources.join("exportaccessors.c");
    build_with(Command::new("cc").arg("-c").arg(c), &object, timeout());

    let bin = dir.join("exportaccessors");
    let mut compile = Command::new(env!("CARGO_BIN_EXE_scivolo-aot"));
    compile.arg("--native-linking").arg(&object).args(["--main", "exportaccessors"]).arg(&sources);
    build_with(&mut compile, &bin, timeout());
    let expected = std::fs::read_to_string(sources.join("exportaccessors.check")).expect("the .check file");
    assert_eq!(run_bin(&bin, &[]), expected);
}

/// An exception thrown out of an exported function C calls returns to the Scala code that called
/// that C code, past the C code, with and without multithreading; on a thread C created it stops
/// the program without a core dump.
#[test]
fn exceptions_leave_c_code_that_exported_functions_return_to() {
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/aot/exportthrow");
    let dir = empty_dir("throw");
    let object = dir.join("exportthrow.o");
    build_with(Command::new("cc").arg("-c").arg(sources.join("exportthrow.c")), &object, timeout());
    let expected = std::fs::read_to_string(sources.join("exportthrow.check")).expect("the .check file");
    for (name, options) in [("threads", &[][..]), ("single", &["--no-multithreading"][..])] {
        let bin = dir.join(name);
        let mut compile = Command::new(env!("CARGO_BIN_EXE_scivolo-aot"));
        compile.args(options).arg("--native-linking").arg(&object).args(["--main", "exportthrow"]);
        build_with(compile.arg(&sources), &bin, timeout());
        assert_eq!(run_bin(&bin, &[]), expected, "{name}");
    }

    let out = output(Command::new(dir.join("threads")).arg("thread"), "run", timeout());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success() && out.stdout.is_empty(), "{stderr}");
    assert!(!out.status.core_dumped(), "a core dump of the heap's reserved memory: {stderr}");
    assert!(stderr.contains("Unhandled exception escaping native callback"), "{stderr}");
}

/// The error with which `scivolo-aot` refuses `tests/aot/exportclashes/name.scala`.
fn refusal(name: &str) -> String {
    let source =
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../tests/aot/exportclashes/{name}.scala"));
    let mut compile = Command::new(env!("CARGO_BIN_EXE_scivolo-aot"));
    compile.arg(source).arg("-o").arg(empty_dir(name).join(name));
    let out = output(&mut compile, "compile", timeout());
    assert_eq!(out.status.code(), Some(1), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn clashing_c_names_of_exports_are_refused() {
    let dup = "scivolo-aot: @exported name \"scivolo_dup\" of A.one is also defined by B.two\n";
    assert_eq!(refusal("dup"), dup);
    let signature = "scivolo-aot: @exported name \"scivolo_sig\" of signature.f has another signature than \
                     the @extern binding in signature.c\n";
    assert_eq!(refusal("signature"), signature);
    let prefix = "scivolo-aot: @exported name \"scivolo_aot_enter_managed\" of prefix.clash: the prefix \
                  scivolo_aot_ is reserved for the runtime of scivolo-aot\n";
    assert_eq!(refusal("prefix"), prefix);
}

#[test]
fn exports_of_the_wrong_kind_are_refused() {
    let refused = |name: &str, what: &str, at: &str| {
        let out = refusal(name);
        assert!(out.contains(&format!("the lowering does not support {what} at ")), "{out}");
        assert!(out.ends_with(&format!("/{name}.scala:{at}\n")), "{out}");
    };
    refused("value", "@exported values, which need @exportAccessors", "4:16");
    refused("method", "@exportAccessors of a method", "4:23");
    refused("lazyvalue", "@exportAccessors of a method", "4:38");
}

#[test]
fn struct_values_passed_to_c_otherwise_than_by_their_fields_are_refused() {
    let stderr = refusal("structvalue");
    assert!(stderr.contains("a @struct value of fields (i32, i32) passed to or from C"), "{stderr}");
}
