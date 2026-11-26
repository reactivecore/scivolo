//! The dependencies and used names scivolo-jvm reports under `--zinc-api`, against those dotty
//! reports to sbt's Zinc for the same sources (`just zinc-deps-record`, tests/zinc/*/expected.tsv).

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The Scala and Java files of directory `dir` of the repository, by their paths from its root.
fn sources(dir: &str) -> Vec<String> {
    let mut files: Vec<String> = std::fs::read_dir(root().join(dir))
        .expect("a test directory")
        .map(|e| e.expect("an entry").file_name().to_string_lossy().into_owned())
        .filter(|f| f.ends_with(".scala") || f.ends_with(".java"))
        .map(|f| format!("{dir}/{f}"))
        .collect();
    files.sort();
    files
}

/// Runs scivolo-jvm from the repository root with `args`, and checks that it succeeds.
fn compile(args: &[&OsStr]) {
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .current_dir(root())
        .arg("--no-javac")
        .args(args)
        .output()
        .expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}

/// The `dep`, `binary` and `use` records of compiling the sources of tests/zinc/`case`, those of
/// its `lib` directory compiled before onto the class path; a binary dependency's class path
/// entry as the recording names it: `jdk`, a jar's file name or `out` for a class file, which
/// must exist.
fn records(case: &str) -> BTreeSet<String> {
    let dir = root().join("tmp/jvm-test").join(format!("zinc-{case}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("an output directory");
    let lib = dir.join("lib");
    let lib_dir = format!("tests/zinc/{case}/lib");
    if root().join(&lib_dir).exists() {
        let files = sources(&lib_dir);
        let mut args: Vec<&OsStr> = vec!["-d".as_ref(), lib.as_os_str()];
        args.extend(files.iter().map(OsStr::new));
        compile(&args);
    }
    let (report, out) = (dir.join("report.tsv"), dir.join("out"));
    let files = sources(&format!("tests/zinc/{case}"));
    let mut args: Vec<&OsStr> = vec!["--zinc-api".as_ref(), "--report".as_ref(), report.as_os_str()];
    args.extend(["--cp".as_ref(), lib.as_os_str(), "-d".as_ref(), out.as_os_str()]);
    args.extend(files.iter().map(OsStr::new));
    compile(&args);
    let text = std::fs::read_to_string(&report).expect("a report");
    let kept = text.lines().filter(|l| ["dep\t", "binary\t", "use\t"].iter().any(|t| l.starts_with(t)));
    kept.map(|l| {
        let mut fields: Vec<&str> = l.split('\t').collect();
        if fields[0] == "binary" {
            let entry = Path::new(fields[5]);
            fields[5] = match (fields[5], entry.extension().is_some_and(|e| e == "jar")) {
                ("", _) => "jdk",
                (_, true) => entry.file_name().and_then(|n| n.to_str()).unwrap_or_default(),
                _ => {
                    assert!(root().join(entry).is_file(), "no class file {entry:?}");
                    "out"
                }
            };
        }
        fields.join("\t")
    })
    .collect()
}

/// Checks that the records of `case` are dotty's.
fn check(case: &str) {
    let expected = std::fs::read_to_string(root().join("tests/zinc").join(case).join("expected.tsv"))
        .expect("the expected records");
    let expected: BTreeSet<String> = expected.lines().map(str::to_owned).collect();
    let actual = records(case);
    let missing: Vec<&String> = expected.difference(&actual).collect();
    let extra: Vec<&String> = actual.difference(&expected).collect();
    assert!(missing.is_empty() && extra.is_empty(), "missing: {missing:#?}\nextra: {extra:#?}");
}

#[test]
fn reports_dotty_s_dependencies_of_classes_objects_and_case_classes() {
    check("basic");
}

#[test]
fn reports_inheritance_also_of_local_and_anonymous_classes_and_lambdas() {
    check("inheritance");
}

#[test]
fn reports_imports_renames_exports_and_type_aliases() {
    check("imports");
}

#[test]
fn reports_inline_calls_and_what_their_expansions_use() {
    check("inline");
}

#[test]
fn reports_givens_and_using_clauses() {
    check("givens");
}

#[test]
fn reports_java_sources_and_jdk_classes() {
    check("java");
}

/// Synthesized mirrors give other trees than dotty's (an anonymous sum mirror class, the proxies
/// of `summon`'s expansion), so only the records of the mirrored classes are compared.
#[test]
fn reports_the_classes_of_synthesized_mirrors_and_their_constructors_and_children() {
    let expected = std::fs::read_to_string(root().join("tests/zinc/mirrors/expected.tsv")).expect("records");
    let actual = records("mirrors");
    let mirrored = ["Dog", "Animal", "Cat"];
    let wanted = expected.lines().filter(|l| mirrored.iter().any(|c| l.contains(c)));
    let missing: Vec<&str> = wanted.filter(|l| !actual.contains(*l)).collect();
    assert!(missing.is_empty(), "missing: {missing:#?}");
}

#[test]
fn reports_classes_of_a_class_path_directory_by_the_class_file_beside_their_tasty() {
    check("classpath");
}
