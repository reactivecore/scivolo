//! `--timings-json` names the phases, files and classes of a run.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Files whose second gives the first an inferred type, with names JSON escapes.
const PROGRAM: [(&str, &str); 2] = [
    ("A.scala", "package a\nclass `quo\"te`:\n  val b = B().inferred\nclass `tab\\tbed`\n"),
    ("B.scala", "package a\nclass B:\n  def inferred = List(1, 2).map(_ + 1)\n"),
];

/// Makes the empty directory tmp/jvm-test/timings-`name`.
fn directory(name: &str) -> PathBuf {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmp/jvm-test");
    let dir = tests.join(format!("timings-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    dir
}

/// Writes `files` into `dir` and runs scivolo-jvm there on them with `options`, the classes going
/// to out and the timings to t.json.
fn compile(dir: &Path, files: &[(&str, &str)], options: &[&str]) -> Output {
    std::fs::create_dir_all(dir.join("out")).expect("an output directory");
    files.iter().for_each(|(file, text)| std::fs::write(dir.join(file), text).expect("a source"));
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.current_dir(dir).args(["-d", "out", "--timings-json", "t.json"]).args(options);
    command.args(files.iter().map(|(file, _)| file)).output().expect("running scivolo-jvm")
}

/// The timings `run` wrote in `dir`.
fn timings(dir: &Path, run: &Output) -> String {
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    std::fs::read_to_string(dir.join("t.json")).expect("the timings")
}

#[test]
fn names_phases_files_and_classes() {
    let dir = directory("names");
    let json = timings(&dir, &compile(&dir, &PROGRAM, &[]));
    let phases = json.lines().find(|l| l.starts_with("\"phases\": ")).expect("the phases");
    for phase in ["open", "parse", "index", "bodies", "finish", "check_annotations", "erasure", "codegen"] {
        assert!(phases.contains(&format!("\"{phase}\": ")), "{phase}: {phases}");
    }
    for (class, file) in [("a.quo\\\"te", "A.scala"), ("a.tab\\tbed", "A.scala"), ("a.B", "B.scala")] {
        let class = format!("{{\"class\": \"{class}\", \"file\": \"{file}\", ");
        let row = json.lines().find(|l| l.starts_with(&class)).unwrap_or_else(|| panic!("{class}: {json}"));
        assert!(row.contains("\"bodies\": ") && row.contains("\"codegen\": "), "{row}");
    }
}

#[test]
fn charges_a_class_inlined_from_a_library_to_no_file() {
    let dir = directory("inlined");
    let library = "object L:\n  inline def made: Runnable = new Runnable { def run() = () }\n";
    timings(&dir, &compile(&dir, &[("L.scala", library)], &[]));
    std::fs::rename(dir.join("out"), dir.join("lib")).expect("the library");
    let files = [("First.scala", "class First:\n  val r = L.made\n"), ("Last.scala", "class Last\n")];
    let json = timings(&dir, &compile(&dir, &files, &["--cp", "lib"]));
    assert!(json.contains("{\"class\": \"First$$anon$1\", \"file\": \"\", "), "{json}");
}

#[test]
fn refuses_several_processes_writing_one_file() {
    let dir = directory("processes");
    let run = compile(&dir, &PROGRAM, &["--processes", "2"]);
    assert!(!run.status.success());
    assert!(!dir.join("t.json").exists());
}
