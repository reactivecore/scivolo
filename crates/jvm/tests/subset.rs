//! Subset compiles as sbt's Zinc runs them: some files of tests/jvm/subset compiled alone against
//! the output directory of an earlier compile, the classes of the other files read back from it.
//!
//! dotty's TASTy beside the sources comes from dotty's own subset compiles, run from the repository
//! root: `scala-cli --power compile -S 3.9.0 -O -sourceroot -O $PWD -d full tests/jvm/subset/*.scala`
//! with `javac -d full tests/jvm/subset/Units.java`, then `scala-cli --power compile -S 3.9.0
//! -O -sourceroot -O $PWD --jar full -d sub F` for `F` Main.scala and later/Shout.scala.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The Scala files of the program, as given on the command line from the repository root.
const SCALA: [&str; 6] = [
    "tests/jvm/subset/Shapes.scala",
    "tests/jvm/subset/Lib.scala",
    "tests/jvm/subset/Macros.scala",
    "tests/jvm/subset/Traits.scala",
    "tests/jvm/subset/Derive.scala",
    MAIN,
];

/// The file whose TASTy dotty's subset compile writes otherwise than its full compile: types of
/// classes read back from TASTy share their prefix with the package clause. dotty's TASTy of
/// each such class lies beside the sources as `dotty-<class>.tasty`.
const MAIN: &str = "tests/jvm/subset/Main.scala";

/// The file with the inline methods and top-level definitions the edit changes.
const LIB: usize = 1;

/// The Java file of the program.
const JAVA: &str = "tests/jvm/subset/Units.java";

const LIBRARY: &str = "ref/libs/scala-library-3.9.0.jar";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Runs scivolo-jvm from the repository root on `files` into `out`, seeing `cp`.
fn compile(out: &Path, cp: Option<&Path>, files: &[&str], report: Option<&Path>) {
    let mut run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    run.current_dir(root());
    if let Some(cp) = cp {
        run.arg("--cp").arg(cp);
    }
    if let Some(report) = report {
        run.arg("--report").arg(report);
    }
    let run = run.arg("-d").arg(out).args(files).output().expect("running scivolo-jvm");
    assert!(run.status.success(), "{files:?}: {}", String::from_utf8_lossy(&run.stderr));
}

/// Determines the files under `dir` by their path from it.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(d) = pending.pop() {
        for entry in std::fs::read_dir(&d).expect("a directory").map(|e| e.expect("an entry").path()) {
            if entry.is_dir() {
                pending.push(entry);
            } else {
                let name = entry.strip_prefix(dir).expect("below dir").to_string_lossy().into_owned();
                out.insert(name, std::fs::read(&entry).expect("a file"));
            }
        }
    }
    out
}

/// Determines the files of `full` written for `source` by report `report`: its class files and
/// their TASTy files, sorted.
fn products(report: &Path, source: &str, full: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
    let text = std::fs::read_to_string(report).expect("a report");
    let records = text.lines().map(|l| l.split('\t').collect::<Vec<_>>());
    let classes: Vec<String> =
        records.filter(|f| f[0] == "class" && f[2] == source).map(|f| f[1].to_owned()).collect();
    let tasty = classes.iter().map(|c| c.replace(".class", ".tasty")).filter(|t| full.contains_key(t));
    let mut out: Vec<String> = tasty.collect();
    out.extend(classes);
    out.sort();
    out
}

/// Copies directory `from` to `to` without the files `left_out`.
fn copy_without(from: &Path, to: &Path, left_out: &[String]) {
    let _ = std::fs::remove_dir_all(to);
    for (name, bytes) in files(from).into_iter().filter(|(n, _)| !left_out.contains(n)) {
        let path = to.join(name);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("a directory");
        std::fs::write(path, bytes).expect("a copy");
    }
}

/// The trees and positions of TASTy `bytes`.
fn trees(bytes: &[u8]) -> [Vec<u8>; 2] {
    let file = tasty::Tasty::parse(bytes).expect("a TASTy file");
    ["ASTs", "Positions"].map(|name| file.section(name).expect(name).bytes.to_vec())
}

fn uuid(bytes: &[u8]) -> [u8; 16] {
    tasty::Tasty::parse(bytes).expect("a TASTy file").header.uuid
}

/// Checks the files `sub` of a subset compile of `source` against those of full compile `full`:
/// the same bytes, but for the differing TASTy of [`MAIN`], whose trees and positions are those of
/// dotty's `dotty-<class>.tasty`, and whose class files differ from the full compile's only in the
/// TASTy's UUID.
fn check_subset(source: &str, sub: &BTreeMap<String, Vec<u8>>, full: &BTreeMap<String, Vec<u8>>) {
    for (name, bytes) in sub {
        let full_bytes = full.get(name).unwrap_or_else(|| panic!("{source}: {name} not in the full compile"));
        if bytes == full_bytes {
            continue;
        }
        let tasty_name = format!("{}.tasty", name.split(['$', '.']).next().expect("a class name"));
        match (source == MAIN, name.ends_with(".tasty")) {
            (false, _) => panic!("{source}: {name} differs from the full compile"),
            (true, true) => {
                let simple = name.rsplit('/').next().expect("a file name");
                let dotty = std::fs::read(root().join("tests/jvm/subset").join(format!("dotty-{simple}")));
                let dotty = dotty.expect("dotty's TASTy");
                assert!(trees(bytes) == trees(&dotty), "{source}: {name}'s trees differ from dotty's");
            }
            (true, false) => {
                let (old, new) = (uuid(&full[&tasty_name]), uuid(&sub[&tasty_name]));
                let at = full_bytes.windows(16).position(|w| w == old);
                let at = at.unwrap_or_else(|| panic!("{source}: {name} differs from the full compile"));
                let mut expected = full_bytes.clone();
                expected[at..at + 16].copy_from_slice(&new);
                assert!(bytes == &expected, "{source}: {name} differs from the full compile");
            }
        }
    }
}

/// Runs `main` with `java -Xverify:all` on class path `cp`; its output.
fn java(cp: &[&Path], main: &str) -> String {
    let mut classpath: Vec<PathBuf> = cp.iter().map(|p| p.to_path_buf()).collect();
    classpath.push(root().join(LIBRARY));
    let classpath = std::env::join_paths(classpath).expect("a class path");
    let run = Command::new("java").arg("-Xverify:all").arg("-cp").arg(classpath).arg(main).output();
    let run = run.expect("java");
    assert!(run.status.success(), "{main}: {}", String::from_utf8_lossy(&run.stderr));
    String::from_utf8_lossy(&run.stdout).into_owned()
}

fn has_java() -> bool {
    ["java", "javac"].into_iter().all(|tool| Command::new(tool).arg("-version").output().is_ok())
}

/// Each Scala file of the program, compiled alone against the full compile's output, once with
/// its own old classes there and once without them, writes the full compile's classes: a sealed
/// hierarchy and its exhaustive match, companions, enums, case classes with defaults, an inline
/// method with an inline accessor, top-level definitions with inline and transparent matches,
/// opaque types, givens, a macro definition, a Java class, traits with fields mixed in, value
/// classes, mirrors and derivation, exports, protected members and a package object.
#[test]
fn files_compiled_alone_write_the_classes_of_the_full_compile() {
    if !has_java() {
        eprintln!("no java or javac on the PATH: skipped");
        return;
    }
    let dir = root().join("tmp/jvm-test/subset");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    let (out, report) = (dir.join("full"), dir.join("report.txt"));
    compile(&out, None, &[&SCALA[..], &[JAVA]].concat(), Some(&report));
    let full = files(&out);
    let check = std::fs::read_to_string(root().join("tests/jvm/subset/Main.check")).expect("Main.check");
    assert_eq!(java(&[&out], "subset.Main"), check);

    for (i, source) in SCALA.iter().enumerate() {
        let stale = dir.join(format!("stale{i}"));
        compile(&stale, Some(&out), &[source], None);
        let written = files(&stale);
        let expected = products(&report, source, &full);
        assert_eq!(written.keys().cloned().collect::<Vec<_>>(), expected, "{source}");
        check_subset(source, &written, &full);

        let cp = dir.join(format!("cp{i}"));
        copy_without(&out, &cp, &expected);
        let fresh = dir.join(format!("fresh{i}"));
        compile(&fresh, Some(&cp), &[source], None);
        assert!(files(&fresh) == written, "{source}: its old classes on the class path change it");
        assert_eq!(java(&[&fresh, &cp], "subset.Main"), check, "{source}");
    }
}

/// A file added after the full compile calls a macro of the project, read back from the output
/// directory, and writes dotty's TASTy.
#[test]
fn a_later_file_expands_a_macro_of_the_project() {
    if !has_java() {
        eprintln!("no java or javac on the PATH: skipped");
        return;
    }
    let dir = root().join("tmp/jvm-test/subset-macro");
    let _ = std::fs::remove_dir_all(&dir);
    let (full, later) = (dir.join("full"), dir.join("later"));
    compile(&full, None, &[&SCALA[..], &[JAVA]].concat(), None);
    compile(&later, Some(&full), &["tests/jvm/subset/later/Shout.scala"], None);
    let ours = std::fs::read(later.join("subset/Shout.tasty")).expect("our TASTy");
    let dotty = std::fs::read(root().join("tests/jvm/subset/later/dotty-Shout.tasty")).expect("dotty's");
    assert!(ours == dotty, "Shout.tasty differs from dotty's");
    assert_eq!(java(&[&later, &full], "subset.Shout"), "HI! HELLO! dot\n");
}

/// Zinc's steps after an edit of Lib.scala's bodies, an inline one among them: the edited file
/// and then its users recompiled into the output directory they read, their old classes deleted,
/// write what a full compile of the edited program writes.
#[test]
fn edited_files_and_their_users_recompile_into_the_output_directory() {
    if !has_java() {
        eprintln!("no java or javac on the PATH: skipped");
        return;
    }
    let (dir, given) = copied_program("subset-edit");
    let given: Vec<&str> = given.iter().map(String::as_str).collect();
    let (out, report) = (dir.join("out"), dir.join("report.txt"));
    compile(&out, None, &given, Some(&report));

    edit(given[LIB], &[("x * 2", "x * 3"), ("x * x", "x * x + 1")]);
    let before = files(&out);
    let main = given[SCALA.len() - 1];
    let reshared = products(&report, main, &before);
    for source in [given[LIB], main] {
        for name in products(&report, source, &before) {
            std::fs::remove_file(out.join(name)).expect("an old class");
        }
        compile(&out, Some(&out), &[source], None);
    }

    let full = dir.join("full");
    compile(&full, None, &given, None);
    let kept = |f: &(&String, &Vec<u8>)| !reshared.contains(f.0);
    let (ours, theirs) = (files(&out), files(&full));
    assert!(ours.keys().eq(theirs.keys()), "the files differ from a full compile's");
    assert!(
        ours.iter().filter(kept).eq(theirs.iter().filter(kept)),
        "the classes differ from a full compile"
    );
    let printed = java(&[&out], "subset.Main");
    assert_eq!(printed, java(&[&full], "subset.Main"));
    assert!(printed.contains("\n10\n") && printed.contains("hello 63"), "{printed}");
}

/// Copies the program's files into a fresh directory tmp/jvm-test/`name`/src; the directory and
/// the copies' paths from the repository root.
fn copied_program(name: &str) -> (PathBuf, Vec<String>) {
    let dir = root().join("tmp/jvm-test").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("a source directory");
    let sources = [&SCALA[..], &[JAVA]].concat();
    let to = format!("tmp/jvm-test/{name}/src");
    let given: Vec<String> = sources.iter().map(|f| f.replace("tests/jvm/subset", &to)).collect();
    for (from, to) in sources.iter().zip(&given) {
        std::fs::copy(root().join(from), root().join(to)).expect("a copy");
    }
    (dir, given)
}

/// Replaces in file `path` from the repository root each pair's first text by its second.
fn edit(path: &str, replacements: &[(&str, &str)]) {
    let path = root().join(path);
    let text = std::fs::read_to_string(&path).expect("a source");
    let edited = replacements.iter().fold(text, |text, (from, to)| text.replace(from, to));
    std::fs::write(&path, edited).expect("the edited source");
}

/// A definition renamed in Lib.scala and at its use in Main.scala: both files compiled against the
/// old classes write what a full compile writes, and the old Main.scala, compiled against the new
/// classes before the old ones, is refused, as dotty refuses it (E006 Not found: twice).
#[test]
fn old_classes_of_recompiled_files_are_not_seen() {
    let (dir, given) = copied_program("subset-stale");
    let given: Vec<&str> = given.iter().map(String::as_str).collect();
    let (old, report) = (dir.join("old"), dir.join("report.txt"));
    compile(&old, None, &given, Some(&report));

    let main = given[SCALA.len() - 1];
    edit(given[LIB], &[("def twice(x: Int): Int = x * 2", "def thrice(x: Int): Int = x * 3")]);
    edit(main, &[("twice(21)", "thrice(14)")]);
    let new = dir.join("new");
    compile(&new, Some(&old), &[given[LIB], main], None);
    let full = dir.join("full");
    compile(&full, None, &given, None);
    let (reshared, full) = (products(&report, main, &files(&old)), files(&full));
    for (name, bytes) in files(&new).iter().filter(|(n, _)| !reshared.contains(n)) {
        assert!(full[name] == *bytes, "{name} differs from the full compile");
    }

    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .current_dir(root())
        .args(["--cp".as_ref(), new.as_os_str(), "--cp".as_ref(), old.as_os_str(), "-d".as_ref()])
        .arg(dir.join("refused"))
        .arg(MAIN)
        .output()
        .expect("running scivolo-jvm");
    assert!(!run.status.success(), "the old Main.scala sees the old twice");
}
