//! A run of scivolo-jvm in several processes (`--processes`) writes what one process writes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Files whose output reads another file's inline method, trait setter, case class, derived
/// instance, default argument and inferred type.
const PROGRAM: [(&str, &str); 4] = [
    (
        "Shapes.scala",
        "package shapes\n\
         import scala.deriving.Mirror\n\
         trait Show[A]:\n  def show(a: A): String\n\
         object Show:\n  inline def derived[A](using m: Mirror.Of[A]): Show[A] = a => a.toString\n\
         case class Circle(r: Double = 1.0) derives Show\n\
         case class Square(side: Double) derives Show\n",
    ),
    (
        "Counter.scala",
        "package shapes\n\
         trait Counter:\n  var count: Int = 0\n  def tick(): Unit = count += 1\n\
         object Area:\n  inline def twice(x: Double): Double = x * 2\n  def of(c: Circle) = c.r * c.r * 3.14\n",
    ),
    (
        "Main.scala",
        "package shapes\n\
         object Main extends Counter:\n  def main(args: Array[String]): Unit =\n    tick()\n    \
         println(summon[Show[Circle]].show(Circle()))\n    println(Area.twice(Area.of(Circle(2))) + count)\n",
    ),
    ("Square.scala", "package shapes\nobject Squares:\n  def area(s: Square): Double = s.side * s.side\n"),
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Writes `files` into tmp/jvm-test/processes-`name`/src, empty before.
fn sources(name: &str, files: &[(&str, &str)]) -> (PathBuf, Vec<PathBuf>) {
    let dir = root().join("tmp/jvm-test").join(format!("processes-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("a source directory");
    let paths = files.iter().map(|(file, text)| {
        let path = dir.join("src").join(file);
        std::fs::write(&path, text).expect("a source");
        path
    });
    let paths = paths.collect();
    (dir, paths)
}

/// Runs scivolo-jvm in `processes` processes on `paths` into `dir`/out-`processes`, with a report.
fn compile(dir: &Path, paths: &[PathBuf], processes: u16) -> Output {
    compile_on(dir, paths, processes, &[])
}

/// Runs `compile` with the class path `cp`.
fn compile_on(dir: &Path, paths: &[PathBuf], processes: u16, cp: &[PathBuf]) -> Output {
    let out = dir.join(format!("out-{processes}"));
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    cp.iter().for_each(|jar| _ = command.arg("--cp").arg(jar));
    command
        .args(["--no-javac", "--zinc-api", "--processes", &processes.to_string(), "--report"])
        .arg(dir.join(format!("report-{processes}.tsv")))
        .arg("-d")
        .arg(&out)
        .args(paths)
        .output()
        .expect("running scivolo-jvm")
}

/// Compiles `files` on the class path `cp` in one process and in one per file; asserts that both
/// succeed and print the same stderr, and returns it.
fn assert_same_stderr(name: &str, files_of_run: &[(&str, &str)], cp: &[PathBuf]) -> String {
    let (dir, paths) = sources(name, files_of_run);
    let each = u16::try_from(paths.len()).expect("a few files");
    let [one, many] = [1, each].map(|processes| {
        let run = compile_on(&dir, &paths, processes, cp);
        let stderr = String::from_utf8_lossy(&run.stderr).into_owned();
        assert!(run.status.success(), "{processes}: {stderr}");
        stderr
    });
    assert_eq!(one, many);
    one
}

#[test]
fn prints_whole_warnings_in_the_order_of_one_process() {
    let pattern = "  val (c, d): (Int, String) = (1, \"s\")\n";
    let small = format!("package w\nobject A:\n{pattern}");
    let large = format!(
        "package w\nobject B:\n  def f(x: Any): Int =\n  {pattern}    c\n{pattern}  def pad: Int = 1\n"
    );
    let stderr = assert_same_stderr("warnings", &[("A.scala", &small), ("B.scala", &large)], &[]);
    assert_eq!(stderr.matches("are no longer supported").count(), 3, "{stderr}");
}

#[test]
fn prints_a_warning_a_macro_reports_in_a_file_of_another_group() {
    let jar = root().join("tests/macros/lib/macros-jvm.jar");
    let inline =
        "package w\nobject A:\n  inline def w: Int = macrolib.Warnings.warned(1 + 2)\n  def pad: Int = 1\n";
    let user = "package w\nobject B:\n  def run: Int = A.w\n";
    let stderr = assert_same_stderr("macro-warning", &[("A.scala", inline), ("B.scala", user)], &[jar]);
    assert!(stderr.contains(": warned\n") && stderr.contains(": warned here\n"), "{stderr}");
}

/// The files under `dir` by their path from it, with their bytes.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut found = BTreeMap::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            found.extend(files(&path).into_iter().map(|(file, bytes)| (format!("{name}/{file}"), bytes)));
        } else {
            found.insert(name, std::fs::read(&path).expect("an output file"));
        }
    }
    found
}

/// The records of report `path`, sorted.
fn records(path: &Path) -> Vec<String> {
    let mut lines: Vec<String> =
        std::fs::read_to_string(path).expect("a report").lines().map(str::to_owned).collect();
    lines.sort();
    lines
}

/// Compiles `files` in one process and in one process per file, each file's group typing the
/// others with their bodies left out; asserts that both write the same files and records, and
/// returns the stdout of both runs.
fn assert_same_output(name: &str, files_of_run: &[(&str, &str)]) -> [String; 2] {
    let (dir, paths) = sources(name, files_of_run);
    let each = u16::try_from(paths.len()).expect("a few files");
    let stdouts = [1, each].map(|processes| {
        let run = compile(&dir, &paths, processes);
        assert!(run.status.success(), "{processes}: {}", String::from_utf8_lossy(&run.stderr));
        String::from_utf8_lossy(&run.stdout).into_owned()
    });
    let (one, many) = (files(&dir.join("out-1")), files(&dir.join(format!("out-{each}"))));
    assert!(!one.is_empty());
    assert_eq!(one.keys().collect::<Vec<_>>(), many.keys().collect::<Vec<_>>());
    let differing: Vec<&String> = one.keys().filter(|f| one[*f] != many[*f]).collect();
    assert!(differing.is_empty(), "{differing:?}");
    assert_eq!(records(&dir.join("report-1.tsv")), records(&dir.join(format!("report-{each}.tsv"))));
    stdouts
}

#[test]
fn writes_the_files_and_records_of_one_process() {
    assert_same_output("same", &PROGRAM);
}

#[test]
fn keeps_the_inits_of_traits_and_objects_whose_statements_are_left_out() {
    assert_same_output(
        "inits",
        &[
            (
                "Reg.scala",
                "package p\nobject Log:\n  var names: List[String] = Nil\ntrait Reg:\n  Log.names = \"r\" :: Log.names\n",
            ),
            (
                "Loaded.scala",
                "package p\nobject Loaded:\n  println(\"load\")\n  val name: String = \"o\"\nclass Noisy:\n  println(\"x\")\n",
            ),
            (
                "Use.scala",
                "package p\nclass C extends Reg\nobject Use:\n  def name: String = Loaded.name\n  def make(): Unit =\n    new Noisy()\n    ()\n  val f: Reg = new Reg {}\n",
            ),
        ],
    );
}

#[test]
fn keeps_the_super_calls_of_stackable_traits() {
    assert_same_output(
        "super",
        &[
            (
                "Loud.scala",
                "package p\ntrait Base:\n  def greet: String = \"b\"\ntrait Loud extends Base:\n  override def greet: String = super.greet.toUpperCase\ntrait Init extends Base:\n  println(super.greet)\n",
            ),
            ("C.scala", "package p\nclass C extends Base with Loud\nclass D extends Init\n"),
        ],
    );
}

#[test]
fn refuses_the_mirror_of_a_sealed_trait_with_an_anonymous_child_in_another_group() {
    let sealed = "package p\nsealed trait T\ncase class A() extends T\nobject Hidden:\n  def make: T = new T {}\n  def pad: Int = 1\n";
    let user = "package p\nobject Use:\n  def m: Any = summon[scala.deriving.Mirror.SumOf[T]]\n";
    let (dir, paths) = sources("sealed", &[("T.scala", sealed), ("Use.scala", user)]);
    for processes in [1, 2] {
        let run = compile(&dir, &paths, processes);
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert!(!run.status.success(), "{processes}");
        assert!(stderr.contains("anonymous or inaccessible subclasses"), "{processes}: {stderr}");
    }
}

#[test]
fn keeps_lazy_vals_vars_enums_and_deferred_givens_of_traits() {
    assert_same_output(
        "members",
        &[
            (
                "T.scala",
                "package p\nimport scala.compiletime.{deferred, uninitialized}\ntrait Ord[A]:\n  def lt(a: A, b: A): Boolean\ntrait T:\n  type E\n  given Ord[E] = deferred\n  lazy val l: Int = 1 + 1\n  var v: Int = 2\n  var u: String = uninitialized\nenum Color:\n  case Red, Green\n",
            ),
            (
                "C.scala",
                "package p\ngiven Ord[Int] = (a, b) => a < b\nclass C extends T:\n  type E = Int\nobject Use:\n  def c: Color = Color.Green\n  def l: Int = C().l\n",
            ),
        ],
    );
}

#[test]
fn writes_the_classes_of_inlined_code_with_the_file_of_the_call() {
    let inline = "package p\ntrait Named:\n  def name: String\nobject B:\n  \
                  inline def make(inline n: String): Named = new Named { def name: String = n }\n  \
                  inline def local: Int =\n    class L(val v: Int):\n      def twice: Int = v * 2\n    L(4).twice\n  \
                  def pad: Int = 1\n";
    let user = "package p\nobject Use:\n  def n: String = B.make(\"x\").name\n  def l: Int = B.local\n";
    assert_same_output("inlined", &[("B.scala", inline), ("Use.scala", user)]);
}

#[test]
fn keeps_given_aliases_of_traits_uncached() {
    let ords = "package p\ntrait Ords:\n  val base: Ordering[Int] = Ordering.Int\n  \
                given ord: Ordering[Int] = base\n  given me: Ords = this\n  def pad: Int = 1\n";
    assert_same_output("aliases", &[("T.scala", ords), ("C.scala", "package p\nclass C extends Ords\n")]);
}

#[test]
fn compiles_macros_of_the_same_run_with_all_bodies_and_forwards_their_output() {
    let mac = "package mr\nimport scala.quoted.*\nobject Mac:\n  inline def shout(inline s: String): String = ${ shoutImpl('s) }\n  \
               def shoutImpl(s: Expr[String])(using Quotes): Expr[String] =\n    print(\"expanding\")\n    Expr(s.valueOrAbort.toUpperCase)\n";
    let users =
        "package mr\nobject Use:\n  def main(args: Array[String]): Unit = println(Mac.shout(\"hi\"))\n";
    let [one, many] = assert_same_output("macros", &[("Mac.scala", mac), ("Use.scala", users)]);
    assert!(one.contains("expanding") && many.contains("expanding"), "{one:?} {many:?}");
}

#[test]
fn writes_nothing_and_reports_an_error_once_when_one_group_refuses() {
    let broken = ("Broken.scala", "package shapes\nobject Broken:\n  def size: Int = \"no\"\n");
    let (dir, paths) = sources("refused", &[PROGRAM[0], PROGRAM[1], PROGRAM[3], broken]);
    let run = compile(&dir, &paths, 2);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success(), "{stderr}");
    assert_eq!(stderr.matches("Required: Int").count(), 1, "{stderr}");
    assert!(files(&dir.join("out-2")).is_empty());
    let problems = records(&dir.join("report-2.tsv")).into_iter().filter(|r| r.starts_with("problem"));
    assert_eq!(problems.count(), 1);
    assert!(!records(&dir.join("report-2.tsv")).iter().any(|r| r.starts_with("class")));
}
