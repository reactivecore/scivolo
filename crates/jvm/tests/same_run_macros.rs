//! Macros defined and called in one run: the calling files compiled after the others, as dotty
//! suspends them. dotty's TASTy and module class files beside the sources come from one dotty run
//! from the repository root:
//! `scala-cli --power compile -S 3.9.0 -O -sourceroot -O $PWD -d out tests/jvm/samerunmacro/*.scala`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The files of the program, from the repository root.
const FILES: [&str; 3] = [
    "tests/jvm/samerunmacro/Mac.scala",
    "tests/jvm/samerunmacro/Use.scala",
    "tests/jvm/samerunmacro/Later.scala",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Runs scivolo-jvm from the repository root on `files` into `out`.
fn compile(out: &Path, files: &[&str]) -> Output {
    compile_with(&[], out, files)
}

/// Runs scivolo-jvm from the repository root with options `args` on `files` into `out`.
fn compile_with(args: &[&str], out: &Path, files: &[&str]) -> Output {
    let mut run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    run.current_dir(root()).args(args).arg("-d").arg(out).args(files);
    run.output().expect("running scivolo-jvm")
}

/// Under `--zinc-api` the files calling a macro of the run are refused, not compiled in a later
/// run (#390); the file defining the macro is not.
#[test]
fn macros_called_in_their_run_are_refused_under_zinc_api() {
    let out = root().join("tmp/jvm-test/samerunmacro-zinc");
    let _ = std::fs::remove_dir_all(&out);
    let run = compile_with(&["--zinc-api"], &out, &FILES);
    assert!(!run.status.success(), "compiled under --zinc-api");
    let stderr = String::from_utf8_lossy(&run.stderr);
    for file in &FILES[1..] {
        assert!(stderr.contains(&format!("{file}: ")), "{file} not refused: {stderr}");
    }
    assert!(!stderr.contains(&format!("{}: ", FILES[0])), "Mac.scala refused: {stderr}");
    assert!(stderr.contains("a macro implementation defined in the same run"), "{stderr}");
    assert!(!out.with_extension("earlier").exists(), "a later run started");
}

/// A macro of Mac.scala called from Use.scala and from Later.scala, which Use.scala also calls:
/// both callers compile after Mac.scala, write dotty's TASTy and module classes, whose line
/// numbers give the expansion the line of the call's file at the splice's offset in Mac.scala
/// (#382), and run. The stale directory of an interrupted earlier run beside the output is not
/// read and is removed.
#[test]
fn macros_called_in_their_run_expand_after_their_file_compiles() {
    let out = root().join("tmp/jvm-test/samerunmacro");
    let _ = std::fs::remove_dir_all(&out);
    let earlier = out.with_extension("earlier");
    std::fs::create_dir_all(earlier.join("mr")).expect("a stale directory");
    std::fs::write(earlier.join("mr/Later.tasty"), b"stale").expect("a stale TASTy file");
    let run = compile(&out, &FILES);
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert!(!earlier.exists(), "{earlier:?} left behind");
    for class in ["Use", "Later"] {
        let ours = std::fs::read(out.join(format!("mr/{class}.tasty"))).expect("our TASTy");
        let dotty = root().join(format!("tests/jvm/samerunmacro/dotty-{class}.tasty"));
        assert!(ours == std::fs::read(dotty).expect("dotty's TASTy"), "{class}.tasty differs from dotty's");
        let ours = std::fs::read(out.join(format!("mr/{class}$.class"))).expect("our module class");
        let dotty = root().join(format!("tests/jvm/samerunmacro/dotty-{class}-module.class"));
        assert!(ours == std::fs::read(dotty).expect("dotty's class"), "{class}$.class differs from dotty's");
    }
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: not run");
        return;
    }
    let classpath =
        format!("{}:{}", out.display(), root().join("ref/libs/scala-library-3.9.0.jar").display());
    let run =
        Command::new("java").args(["-Xverify:all", "-cp", &classpath, "mr.Use"]).output().expect("java");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "HI\nAA\n");
}

/// A macro called in the file that defines it is refused, as dotty rejects it ("Cannot call macro
/// method shoutImpl defined in the same source file").
#[test]
fn macros_called_in_their_own_file_are_refused() {
    let dir = root().join("tmp/jvm-test/samerunmacro-self");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    let text = std::fs::read_to_string(root().join(FILES[0])).expect("Mac.scala");
    let source = dir.join("Self.scala");
    std::fs::write(&source, format!("{text}\nobject Self:\n  val x = Mac.shout(\"hi\")\n"))
        .expect("Self.scala");
    let run = compile(&dir.join("out"), &[source.to_str().expect("a path")]);
    assert!(!run.status.success());
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(stderr.contains("a macro implementation defined in the same run"), "{stderr}");
}
