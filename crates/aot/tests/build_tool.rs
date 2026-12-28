//! What `scivolo-aot -d` gives a build tool, as scivolo-jvm gives it for the JVM: NIR and TASTy
//! files, the report of the run with what sbt's Zinc knows of the classes, and compiles of some
//! files against the output of an earlier compile.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A program of classes, traits and objects, a main class, annotations and a local class.
const SPECS: &str = "package specs\n\
                     trait Suite\n\
                     abstract class Base extends Suite\n\
                     class MySpec extends Base\n\
                     object Runner:\n  def main(args: Array[String]): Unit = println(new MySpec)\n\
                     object Outer:\n  class Nested\n\
                     class Annotated:\n  @deprecated def old(): Unit = ()\n\
                     def local(): Int =\n  class Local\n  List(1, 2).map(_ + 1).sum\n";

/// The classes, traits and objects the program of [`USES_LIB`] uses: a trait with a concrete
/// method, a value and a lazy value, a sealed hierarchy, an enum, an inline method, a given and a
/// top-level method. A trait with a lazy value but no value would initialize when mixed into a
/// class compiled with it, not when read from TASTy, as in dotty (`TreeInfo.defKind`,
/// `TreeUnpickler.indexStats`).
const LIB: &str = "package two\n\n\
                   trait Shape:\n  def area: Double\n  def describe: String = s\"shape of $area\"\n  \
                   val corners: Int = 4\n  lazy val rounded: Int = area.toInt + corners\n\n\
                   sealed trait Color\ncase object Red extends Color\n\
                   case class Rgb(r: Int, g: Int, b: Int) extends Color\n\n\
                   enum Size:\n  case Small, Large\n\n\
                   class Lib(val n: Int):\n  def twice: Int = n * 2\n  inline def thrice: Int = n * 3\n\n\
                   object Lib:\n  given Ordering[Lib] = Ordering.by(_.n)\n\n\
                   def triple(n: Int): Int = n * 3\n";

/// A program using [`LIB`].
const USES_LIB: &str = "package two\n\n\
                        class Square(side: Double) extends Shape:\n  def area: Double = side * side\n\n\
                        object Main:\n  def name(c: Color): String = c match\n    case Red => \"red\"\n    \
                        case Rgb(r, _, _) => s\"rgb $r\"\n  def main(args: Array[String]): Unit =\n    \
                        val l = Lib(7)\n    println(l.twice + l.thrice)\n    \
                        println(Square(2).describe + Square(3).rounded)\n    \
                        println(name(Rgb(1, 2, 3)) + Size.Large)\n    \
                        println(List(Lib(2), Lib(1)).sorted.map(_.n) :+ triple(2))\n";

/// A program of Scala Native's C interoperability, which dotty refuses on the JVM.
const NATIVE: &str = "import scala.scalanative.unsafe.*\n\nobject N:\n  def main(args: Array[String]): Unit =\n    \
                      Zone:\n      println(fromCString(toCString(\"hi\")))\n";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Writes `sources` (file name, text) into a fresh directory tmp/aot-test/build-tool/`name`; the
/// directory.
fn sources(name: &str, sources: &[(&str, &str)]) -> PathBuf {
    let dir = root().join("tmp/aot-test/build-tool").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    for (file, text) in sources {
        std::fs::write(dir.join(file), text).expect("a source file");
    }
    dir
}

/// Runs `program` in `dir` with `args`.
fn run(program: &Path, dir: &Path, args: &[&str]) -> Output {
    Command::new(program).current_dir(dir).args(args).output().expect("running a compiler")
}

fn aot() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_scivolo-aot"))
}

/// The scivolo-jvm of the build, beside scivolo-aot.
fn jvm() -> PathBuf {
    let jvm = aot().with_file_name(format!("scivolo-jvm{}", std::env::consts::EXE_SUFFIX));
    assert!(jvm.exists(), "{jvm:?} not built; `just test` builds it");
    jvm
}

/// The records of report `file` of `dir`, each split into its fields.
fn records(dir: &Path, file: &str) -> Vec<Vec<String>> {
    let text = std::fs::read_to_string(dir.join(file)).expect("a report");
    text.lines().map(|l| l.split('\t').map(str::to_owned).collect()).collect()
}

/// The files under `dir` by their path from it.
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

fn assert_success(run: &Output) {
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}

#[test]
fn tasty_is_written_beside_the_nir_and_no_class_file() {
    let dir = sources("tasty", &[("Specs.scala", SPECS)]);
    assert_success(&run(&aot(), &dir, &["-d", "out", "Specs.scala"]));
    let written = files(&dir.join("out"));
    for file in [
        "specs/MySpec.nir",
        "specs/MySpec.tasty",
        "specs/Runner$.nir",
        "specs/Runner.nir",
        "specs/Runner.tasty",
    ] {
        assert!(written.contains_key(file), "{file} not in {:?}", written.keys());
    }
    assert!(!written.keys().any(|f| f.ends_with(".class")), "{:?}", written.keys());
    let tasty = tasty::Tasty::parse(&written["specs/MySpec.tasty"]).expect("a TASTy file");
    assert!(tasty.section("ASTs").is_some(), "no trees in MySpec.tasty");
}

#[test]
fn the_report_names_the_files_and_the_main_class() {
    let dir = sources("report", &[("Specs.scala", SPECS)]);
    assert_success(&run(&aot(), &dir, &["--report", "report.tsv", "-d", "out", "Specs.scala"]));
    let records = records(&dir, "report.tsv");
    let has =
        |fields: &[&str]| records.iter().any(|r| r.iter().map(String::as_str).eq(fields.iter().copied()));
    for file in ["specs/MySpec.nir", "specs/MySpec.tasty", "specs/Runner$.nir", "specs/Runner.tasty"] {
        assert!(has(&["class", file, "Specs.scala"]), "{file}: {records:?}");
    }
    let mut products: Vec<String> =
        records.iter().filter(|r| r[0] == "class").map(|r| r[1].clone()).collect();
    products.sort();
    assert!(products.iter().eq(files(&dir.join("out")).keys()), "{products:?}");
    assert!(has(&["main", "specs.Runner", "Specs.scala"]), "{records:?}");
    assert!(!records.iter().any(|r| r[0] == "problem" || r[0] == "api"), "{records:?}");
}

#[test]
fn the_report_names_type_errors_with_their_positions_and_nothing_is_written() {
    let bad = "object Bad:\n  val n: Int = \"one\"\n";
    let dir = sources("report-errors", &[("Bad.scala", bad), ("Good.scala", "object Good\n")]);
    let failed = run(&aot(), &dir, &["--report", "report.tsv", "-d", "out", "Bad.scala", "Good.scala"]);
    assert!(!failed.status.success());
    let records = records(&dir, "report.tsv");
    let errors: Vec<&Vec<String>> = records.iter().filter(|r| r[0] == "problem").collect();
    let [error] = errors[..] else { panic!("{records:?}") };
    let expected = ["problem", "error", "Bad.scala", "2", "15", "27", "  val n: Int = \"one\"", "E007"];
    assert_eq!(error[..8], expected, "{records:?}");
    assert!(!records.iter().any(|r| r[0] == "class") && !dir.join("out").exists(), "{records:?}");
}

/// The members of `java.lang.Object` whose `def` and `name` records differ between the backends:
/// Scala Native's `java.lang.Object` is javalib's, with `@inline` methods, the JVM's the JDK's.
const OBJECT_MEMBERS: [&str; 4] = ["notify", "notifyAll", "wait", "java;lang;Object;init;"];

/// The records of a `--zinc-api` report but `class` records and the `def` and `name` records of
/// [`OBJECT_MEMBERS`], as text: a `def` or `name` record after the class of the `api` record
/// before it, a `binary` record without its class path entry; sorted.
fn zinc_records(records: &[Vec<String>]) -> Vec<String> {
    let (mut out, mut class) = (Vec::new(), String::new());
    for r in records {
        match r[0].as_str() {
            "class" => {}
            "api" => {
                class.clone_from(&r[2]);
                out.push(r.join("\t"));
            }
            "def" | "name" if OBJECT_MEMBERS.contains(&r[1].as_str()) => {}
            "def" | "name" => out.push(format!("{class}\t{}", r.join("\t"))),
            "binary" => out.push(r[..5].join("\t")),
            _ => out.push(r.join("\t")),
        }
    }
    out.sort();
    out
}

/// The classes `records` name for Zinc: each file without extension `extension`, its binary name
/// and its name in Scala.
fn named_classes(records: &[Vec<String>], extension: &str) -> Vec<[String; 3]> {
    let named = records.iter().filter(|r| r[0] == "class" && r.len() == 5);
    let mut out: Vec<[String; 3]> =
        named.map(|r| [r[1].trim_end_matches(extension).to_owned(), r[3].clone(), r[4].clone()]).collect();
    out.sort();
    out
}

#[test]
fn zinc_api_records_are_those_of_scivolo_jvm() {
    let dir = sources("zinc-api", &[("Specs.scala", SPECS)]);
    assert_success(&run(&aot(), &dir, &["--zinc-api", "--report", "aot.tsv", "-d", "aot", "Specs.scala"]));
    let jvm_args = ["--no-javac", "--zinc-api", "--report", "jvm.tsv", "-d", "jvm", "Specs.scala"];
    assert_success(&run(&jvm(), &dir, &jvm_args));
    let (ours, theirs) = (records(&dir, "aot.tsv"), records(&dir, "jvm.tsv"));
    assert!(ours.iter().any(|r| r[0] == "api") && ours.iter().any(|r| r[0] == "name"), "{ours:?}");
    assert_eq!(zinc_records(&ours), zinc_records(&theirs));
    assert_eq!(named_classes(&ours, ".nir"), named_classes(&theirs, ".class"));
}

/// Copies directory `from` to `to` without the files `left_out`.
fn copy_without(from: &Path, to: &Path, left_out: &[String]) {
    for (name, bytes) in files(from).into_iter().filter(|(n, _)| !left_out.contains(n)) {
        let path = to.join(name);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("a directory");
        std::fs::write(path, bytes).expect("a copy");
    }
}

/// The `class`, `main`, `api`, `def`, `name` and `use` records of `source` in `records`, as text:
/// a `def` or `name` record after the class of the `api` record before it; sorted.
fn records_of(records: &[Vec<String>], source: &str) -> Vec<String> {
    let classes: Vec<&str> =
        records.iter().filter(|r| r[0] == "api" && r[1] == source).map(|r| &r[2][..]).collect();
    let (mut out, mut class) = (Vec::new(), None);
    for r in records {
        match r[0].as_str() {
            "class" | "main" if r[2] == source => out.push(r.join("\t")),
            "api" => {
                class = (r[1] == source).then(|| r[2].clone());
                out.extend(class.as_ref().map(|_| r.join("\t")));
            }
            "def" | "name" => out.extend(class.as_ref().map(|c| format!("{c}\t{}", r.join("\t")))),
            "use" if classes.contains(&r[1].as_str()) => out.push(r.join("\t")),
            _ => {}
        }
    }
    out.sort();
    out
}

/// Asserts that each `dep` record of `full` from a class of `source` is in `part`, or, on a class
/// of another source, a `binary` record of `part` on that class's binary name, read from a file of
/// `dir`; and that each `binary` record of `part` read from `out` names a class `full` wrote, as
/// sbt's Zinc finds the source of a class of its output directory.
fn assert_dependencies_kept(
    (full, part): (&[Vec<String>], &[Vec<String>]),
    (source, dir): (&str, &Path),
    out: &str,
) {
    let written: Vec<&str> =
        full.iter().filter(|r| r[0] == "class" && r.len() == 5).map(|r| &r[3][..]).collect();
    for b in part.iter().filter(|r| r[0] == "binary" && r[5].starts_with(out)) {
        assert!(written.contains(&b[4].as_str()), "{source}: {b:?} names no class of {written:?}");
    }
    let classes: Vec<&str> =
        full.iter().filter(|r| r[0] == "api" && r[1] == source).map(|r| &r[2][..]).collect();
    for d in full.iter().filter(|r| r[0] == "dep" && classes.contains(&r[1].as_str())) {
        let kept = part.iter().any(|r| match r[0].as_str() {
            "dep" => r == d,
            "binary" => {
                r[2] == d[1]
                    && r[3] == d[2]
                    && r[4].trim_end_matches('$') == d[3]
                    && dir.join(&r[5]).is_file()
            }
            _ => false,
        });
        assert!(kept, "{source}: {d:?} not in {part:?}");
    }
}

/// Each file of a program, compiled alone into the output of a full compile without the files
/// the report names for it, as sbt's Zinc compiles it, writes the full compile's files and its
/// records, its dependencies on the other file's classes as dependencies on their TASTy files:
/// its classes see the other file's from their TASTy, inline method included. The full compile
/// has its output directory on the class path before it exists, as Zinc passes it.
#[test]
fn a_file_compiled_alone_against_the_output_writes_what_a_full_compile_writes() {
    let dir = sources("subset", &[("Lib.scala", LIB), ("Main.scala", USES_LIB)]);
    let full_args =
        ["--zinc-api", "--report", "report.tsv", "--cp", "full", "-d", "full", "Lib.scala", "Main.scala"];
    assert_success(&run(&aot(), &dir, &full_args));
    let (full, report) = (files(&dir.join("full")), records(&dir, "report.tsv"));
    assert_success(&run(&jvm(), &dir, &["--no-javac", "-d", "jvm", "Lib.scala", "Main.scala"]));
    for source in ["Lib.scala", "Main.scala"] {
        let jvm_part = dir.join(format!("jvm-{source}"));
        let jvm_args = ["--no-javac", "--cp", "jvm", "-d", jvm_part.to_str().expect("a path"), source];
        assert_success(&run(&jvm(), &dir, &jvm_args));
        let own: Vec<String> =
            report.iter().filter(|r| r[0] == "class" && r[2] == source).map(|r| r[1].clone()).collect();
        assert!(
            own.iter().any(|f| f.ends_with(".tasty")) && own.iter().any(|f| f.ends_with(".nir")),
            "{own:?}"
        );
        let out = dir.join(format!("without-{source}"));
        copy_without(&dir.join("full"), &out, &own);
        let out = out.to_str().expect("a path");
        assert_success(&run(
            &aot(),
            &dir,
            &["--zinc-api", "--report", "part.tsv", "--cp", out, "-d", out, source],
        ));
        let part = files(Path::new(out));
        assert!(part.keys().eq(full.keys()), "{source}: {:?}", part.keys());
        for (name, bytes) in part.iter().filter(|(name, bytes)| **bytes != full[*name]) {
            let jvm_tasty = std::fs::read(jvm_part.join(name)).ok().filter(|_| name.ends_with(".tasty"));
            assert!(jvm_tasty.as_ref() == Some(bytes), "{source}: {name} differs from the full compile's");
        }
        let part_report = records(&dir, "part.tsv");
        assert_eq!(records_of(&part_report, source), records_of(&report, source), "{source}");
        assert_dependencies_kept((&report, &part_report), (source, &dir), out);
    }
}

/// A `binary` record names a class path entry given with `--cp`, or none for a class of the
/// libraries scivolo-aot brings itself, as scivolo-jvm names none for the JDK's: sbt's Zinc
/// invalidates a source whose entry is not on the class path it passed.
#[test]
fn binary_records_name_only_the_given_class_path() {
    let dir = sources("binary-entries", &[("Lib.scala", LIB), ("Main.scala", USES_LIB), ("N.scala", NATIVE)]);
    assert_success(&run(&aot(), &dir, &["-d", "lib", "Lib.scala"]));
    let args = ["--zinc-api", "--report", "report.tsv", "--cp", "lib", "-d", "out", "Main.scala", "N.scala"];
    assert_success(&run(&aot(), &dir, &args));
    let records = records(&dir, "report.tsv");
    let entries: Vec<&str> = records.iter().filter(|r| r[0] == "binary").map(|r| r[5].as_str()).collect();
    assert!(entries.contains(&"lib/two/Lib.tasty"), "{records:?}");
    assert!(entries.iter().any(|e| e.is_empty()), "{records:?}");
    assert!(entries.iter().all(|e| e.is_empty() || e.starts_with("lib/")), "{entries:?}");
}

#[test]
fn scala_native_sources_compile_where_scivolo_jvm_refuses_them() {
    let dir = sources("native", &[("N.scala", NATIVE)]);
    assert_success(&run(&aot(), &dir, &["--report", "report.tsv", "-d", "out", "N.scala"]));
    assert!(dir.join("out/N.tasty").is_file() && dir.join("out/N$.nir").is_file());
    let refused = run(&jvm(), &dir, &["--no-javac", "--report", "jvm.tsv", "-d", "jvm", "N.scala"]);
    assert!(!refused.status.success(), "scivolo-jvm compiles Scala Native's C interoperability");
    assert!(records(&dir, "jvm.tsv").iter().any(|r| r[0] == "problem" && r[1] == "error"));
}

/// The options of rc-native-io's build, all but `-Werror`.
const BUILD_OPTIONS: [&str; 5] = [
    "--scalac-option=-deprecation",
    "--scalac-option=-feature",
    "--scalac-option=-Wunused:all",
    "--scalac-option=-no-indent",
    "--scalac-option=-old-syntax",
];

/// A source in braces and the old control syntax, compiled under [`BUILD_OPTIONS`], has its one
/// warning; with `-Werror` the run is refused and writes nothing.
#[test]
fn the_scalac_options_of_a_build_apply() {
    let warned = "object W {\n  def f(implicit x: Int): Int = x\n  val y: Int = f(2)\n  \
                  def g(b: Boolean): Int = if (b) y else 0\n}\n";
    let dir = sources("options", &[("W.scala", warned)]);
    let options = BUILD_OPTIONS;
    let args = [&options[..], &["--report", "warned.tsv", "-d", "warned", "W.scala"]].concat();
    assert_success(&run(&aot(), &dir, &args));
    let severities = |file| {
        let records = records(&dir, file);
        records.iter().filter(|r| r[0] == "problem").map(|r| r[1].clone()).collect::<Vec<_>>()
    };
    assert_eq!(severities("warned.tsv"), ["warning"]);
    assert!(dir.join("warned/W$.nir").is_file());

    let args =
        [&options[..], &["--scalac-option=-Werror", "--report", "fatal.tsv", "-d", "fatal", "W.scala"]]
            .concat();
    assert!(!run(&aot(), &dir, &args).status.success());
    assert_eq!(severities("fatal.tsv"), ["warning", "error"]);
    assert!(!dir.join("fatal").exists());
}

/// Under `-release:17` a class of several files extends `ArrayList` with a `getFirst` of its own,
/// and API of a later release is refused, also what `ExecutorService` inherits only since 19.
#[test]
fn java_output_version_sets_the_jdk_api() {
    let own = "class L extends java.util.ArrayList[String]:\n  def getFirst(): String = \"mine\"\n";
    let uses = "def use(l: L): String = l.getFirst()\n";
    let first = "def f(l: java.util.List[Int]) = l.getFirst()\n";
    let close = "def g(e: java.util.concurrent.ExecutorService) = e.close()\n";
    let files = [("L.scala", own), ("Use.scala", uses), ("First.scala", first), ("Close.scala", close)];
    let dir = sources("release", &files);
    let args = ["--scalac-option=-release:17", "-d", "out"];
    assert_success(&run(&aot(), &dir, &[&args[..], &["L.scala", "Use.scala"]].concat()));
    for (file, member) in [("First.scala", "getFirst"), ("Close.scala", "close")] {
        let refused = run(&aot(), &dir, &[&args[..], &[file]].concat());
        let stderr = String::from_utf8_lossy(&refused.stderr);
        assert!(stderr.contains(&format!("value {member} is not a member of")), "{file}: {stderr}");
        assert_success(&run(&aot(), &dir, &["-d", "out", file]));
    }
}
