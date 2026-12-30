//! A run of scivolo-jvm in several processes (`--processes`) writes what one process writes.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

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
    let each = u16::try_from(files_of_run.len()).expect("a few files");
    assert_same_output_in(name, files_of_run, [1, each], &[])
}

/// Runs `assert_same_output` in each of `counts` processes, the first 1, on the class path `cp`.
fn assert_same_output_in<const N: usize>(
    name: &str,
    files_of_run: &[(&str, &str)],
    counts: [u16; N],
    cp: &[PathBuf],
) -> [String; N] {
    let (dir, paths) = sources(name, files_of_run);
    counts.map(|processes| {
        let run = compile_on(&dir, &paths, processes, cp);
        assert!(run.status.success(), "{processes}: {}", String::from_utf8_lossy(&run.stderr));
        let (one, many) = (files(&dir.join("out-1")), files(&dir.join(format!("out-{processes}"))));
        assert!(!one.is_empty());
        assert_eq!(one.keys().collect::<Vec<_>>(), many.keys().collect::<Vec<_>>());
        let differing: Vec<&String> = one.keys().filter(|f| one[*f] != many[*f]).collect();
        assert!(differing.is_empty(), "{processes}: {differing:?}");
        let [one, many] = [1, processes].map(|n| records(&dir.join(format!("report-{n}.tsv"))));
        assert_eq!(one, many);
        String::from_utf8_lossy(&run.stdout).into_owned()
    })
}

#[test]
fn numbers_pattern_vals_alike_in_every_process() {
    let a = "object P:\n  def pair: (Int, Int) = (1, 2)\nclass C1:\n  def f: Int =\n    val (a, b) = P.pair\n    \
             a + b\ntrait T:\n  val (x, y) = P.pair\n";
    let files = [
        ("A.scala", a),
        ("B.scala", "class D extends T\n"),
        ("Main.scala", "object Main:\n  def main(args: Array[String]): Unit = println(D().x + C1().f)\n"),
        ("U.scala", "trait U extends T:\n  val (v, w) = (x, y)\nclass E extends U\n"),
    ];
    assert_same_output_in("pattern-vals", &files, [1, 2, 4], &[]);
}

#[test]
fn numbers_the_patterns_another_file_asks_for_first_alike_in_every_process() {
    let sum = "for { x <- List(1); y = x + 1; if y > 0; (a, b) = (y, x) } yield a + b\n";
    let late = format!(
        "package p\nobject Late:\n  def f: List[Int] =\n    {sum}  def g =\n    {sum}\
         trait Later:\n  val (v, w) = (7, 8)\n  lazy val (l, m) = (9, 10)\n"
    );
    let files = [
        ("First.scala", "package p\nobject First:\n  def h: Int = Late.g.size\n"),
        ("Second.scala", "package p\nclass Second extends Later:\n  def s: Int = v + l\n"),
        ("Late.scala", late.as_str()),
        ("Third.scala", "package p\nclass Third extends Later:\n  val (i, j) = (w, 1)\n"),
    ];
    assert_same_output_in("asked-first", &files, [1, 2, 4], &[]);
}

#[test]
fn numbers_values_lifted_in_an_inline_argument_alike_in_every_process() {
    let file = |object: &str| {
        format!(
            "package lifts\nclass {object}P:\n  def next(i: Int): {object}P = this\n  \
             def over(a: Int, b: Int = 1): Int = a + b\nobject {object}:\n  def x: {object}P = {object}P()\n  \
             def check(): Unit =\n    assert(x.next(2).over(3) == 4)\n    assert(x.next(3).over(b = 3, a = 5) == 8)\n"
        )
    };
    let (a, b, c) = (file("A"), file("B"), file("C"));
    assert_same_output("lifted", &[("A.scala", &a), ("B.scala", &b), ("C.scala", &c)]);
}

#[test]
fn numbers_other_names_of_bodies_another_file_asks_for_first_alike_in_every_process() {
    let late = "package p\nobject Inl:\n  transparent inline def twice(x: Int): Int = x + x\n  \
                transparent inline def same(inline x: Int, inline y: Int): Int = x + y + x\n  \
                def ctx[T](f: Int ?=> T): T = f(using 1)\nobject Late:\n  def one: Int = 1\n  \
                def f: Int =\n    Inl.same(one, one + 2) + Inl.twice(one + 1) + Inl.ctx(summon[Int])\n  \
                def g =\n    List(Inl.same(one + 4, 2) + Inl.twice(one + 3) + Inl.ctx(summon[Int]))\n";
    let files = [
        ("First.scala", "package p\nobject First:\n  def h: Int = Late.g.size\n"),
        ("Second.scala", "package p\nobject Second:\n  def s: Int = First.h\n"),
        ("Late.scala", late),
        ("Third.scala", "package p\nclass Third:\n  def t: Int = Late.f\n"),
    ];
    assert_same_output_in("other-names", &files, [1, 2, 4], &[]);
}

#[test]
fn keeps_the_output_where_only_names_of_inline_parameters_change_their_order() {
    let late = "package p\nobject Inl:\n  transparent inline def check(inline cond: Boolean): Unit = if !cond then throw new Error(\"no\")\n\
                object Late:\n  def one: Int = 1\n  def f: Int =\n    Inl.check(one > 0)\n    1\n  \
                def g =\n    Inl.check(one > 1)\n    List(one)\n";
    let files = [
        ("First.scala", "package p\nobject First:\n  def h: Int = Late.g.size\n"),
        ("Late.scala", late),
        ("Third.scala", "package p\nclass Third:\n  def t: Int = Late.f\n"),
    ];
    assert_same_output_in("inline-params", &files, [1, 2, 3], &[]);
}

#[test]
fn shares_the_annotations_of_a_file_alike_in_every_process() {
    let late = "package p\nimport scala.annotation.implicitNotFound\nclass mark(s: String) extends scala.annotation.StaticAnnotation\n\
                final case class Pair[@mark(\"t\") A, @specialized(Int) B](@mark(\"a\") a: A, b: B)\n";
    let files = [
        ("First.scala", "package p\nobject First:\n  def h: Int = Pair(1, 2).a\n"),
        ("Second.scala", "package p\nobject Second:\n  def s: Any = Pair.unapply(Pair(1, \"s\"))\n"),
        ("Late.scala", late),
        ("Third.scala", "package p\nclass Third:\n  def t: Any = Pair(3, 4).copy(b = 5)\n"),
    ];
    assert_same_output_in("annotation-trees", &files, [1, 2, 4], &[]);
}

#[test]
fn numbers_by_name_implicits_per_file_as_dotty() {
    let shows = "trait Show[T] { def show(t: T): String }\ncase class Rec(next: Option[Rec])\nobject Show {\n  \
                 given opt: [T] => (s: => Show[T]) => Show[Option[T]] { def show(t: Option[T]) = t.fold(\"\")(s.show) }\n  \
                 given rec: (s: => Show[Option[Rec]]) => Show[Rec] { def show(t: Rec) = s.show(t.next) }\n}\n";
    let files = [
        ("Show.scala", shows),
        ("A.scala", "class A { def a: String = summon[Show[Rec]].show(Rec(None)) }\n"),
        ("B.scala", "class B { def b: String = summon[Show[Rec]].show(Rec(None)) }\n"),
        ("C.scala", "class C { def c: Int = 1 }\n"),
    ];
    assert_same_output_in("by-name-implicits", &files, [1, 2, 4], &[]);
    let written = self::files(&root().join("tmp/jvm-test/processes-by-name-implicits/out-1"));
    for class in ["A$$_lazy_implicit_$2$1.class", "B$$_lazy_implicit_$2$1.class"] {
        assert!(written.contains_key(class), "{:?}", written.keys());
    }
}

#[test]
fn numbers_inline_accessors_alike_in_every_process() {
    let user = "package q\nobject G:\n  def h(c: p.Y): Int =\n    val r = p.O.b(c)\n    r\n";
    let inline = "package p\nclass X(private[p] val x: Int)\nclass Y(private[p] val x: Int)\nobject O:\n  \
                  transparent inline def a(c: X): Int = c.x\n  transparent inline def b(c: Y): Int = c.x\n";
    let both = "package q\nobject H:\n  def k: Int = p.O.a(new p.X(1)) + p.O.b(new p.Y(3))\n";
    let files =
        [("G.scala", user), ("O.scala", inline), ("H.scala", both), ("I.scala", "package q\nclass I\n")];
    assert_same_output_in("accessors", &files, [1, 2, 4], &[]);
}

#[test]
fn numbers_inline_accessors_first_asked_for_in_a_body_alike_in_every_process() {
    let class = |name: &str| format!("class {name}(private[p] var x: Int)\n");
    let get =
        |def: &str, of: &str| format!("  transparent inline def {def}(c: {of}): Int = {{ c.x += 1; c.x }}\n");
    let inline = format!(
        "package p\n{}{}{}object O:\n  def first(c: Z): Int =\n    val r = z(c)\n    r\n{}{}{}",
        class("X"),
        class("Y"),
        class("Z"),
        get("x", "X"),
        get("y", "Y"),
        get("z", "Z")
    );
    let user = "package q\nobject U:\n  def y: Int = p.O.y(new p.Y(1))\n  def x: Int = p.O.x(new p.X(1))\n  \
                def z: Int = p.O.z(new p.Z(1))\n";
    let files = [("O.scala", inline.as_str()), ("U.scala", user), ("V.scala", "package q\nclass V\n")];
    assert_same_output_in("accessor-setters", &files, [1, 2, 3], &[]);
}

#[test]
fn numbers_names_of_macro_annotations_alike_in_every_process() {
    let traced = "package p\nimport macrolib.traced\nimport scala.annotation.experimental\n\
                  @experimental class C:\n  def f: Int =\n    @traced(\"m\") val x: Int = 1\n    x\n\
                  @experimental trait T:\n  @traced(\"m\") val x: Int = 2\n";
    let user = "package p\n@scala.annotation.experimental class D extends T\n";
    let files = [
        ("T.scala", traced),
        ("D.scala", user),
        ("E.scala", "package p\nclass E\n"),
        ("F.scala", "package p\nclass F\n"),
    ];
    let jar = root().join("tests/macros/lib/macros-jvm.jar");
    assert_same_output_in("annotations", &files, [1, 2, 4], &[jar]);
}

#[test]
fn numbers_synthetic_names_alike_in_every_process() {
    let many = "package p\nobject Many:\n  def f(xs: List[Int]): Int =\n    lazy val z = xs.size\n    \
                def go(i: Int): Int = if i > z then i else go(i + 1)\n    val k = new Object { override def toString = \"k\" }\n    \
                xs.map(_ + go(1)).foldLeft(0)(_ + _) + k.toString.size\n  class Local:\n    \
                lazy val z: Int = 3\n    def r(xs: List[Int]): Int =\n      xs.foreach(x => if x > 1 then return x)\n      0\n  \
                inline def anon: Object = new Object { override def toString = \"i\" }\n\
                trait Lazy:\n  lazy val z: Int = 1\n  val fn: Int => Int = x => x + z\n  def d(x: Int = 1)(y: Int = x): Int = x + y\n  \
                val t: PartialFunction[Int, Int] = { case 1 => 2 }\n";
    let user = "package p\nclass User extends Lazy:\n  lazy val q: Int = Many.f(List(1)) + d()()\n  \
                val o = Many.anon\n  def u = { val o = Many.anon; val f = (x: Int) => x + q; f(1) }\n";
    let files = [
        ("Many.scala", many),
        ("User.scala", user),
        ("Other.scala", "package p\nclass Other extends Lazy:\n  def g = Many.Local().r(Nil) + fn(2)\n"),
        ("Last.scala", "package p\nobject Last extends Lazy:\n  val s = Many.anon.toString\n"),
    ];
    assert_same_output_in("synthetic", &files, [1, 2, 4], &[]);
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
fn compiles_macros_of_the_same_run_in_one_process_and_forwards_their_output() {
    let mac = "package mr\nimport scala.quoted.*\nobject Mac:\n  inline def shout(inline s: String): String = ${ shoutImpl('s) }\n  \
               def shoutImpl(s: Expr[String])(using Quotes): Expr[String] =\n    print(\"expanding\")\n    Expr(s.valueOrAbort.toUpperCase)\n";
    let users =
        "package mr\nobject Use:\n  def main(args: Array[String]): Unit = println(Mac.shout(\"hi\"))\n";
    let [one, many] = assert_same_output("macros", &[("Mac.scala", mac), ("Use.scala", users)]);
    assert!(one.contains("expanding"), "{one:?}");
    assert_eq!(one, many);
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

#[test]
fn calls_the_user_s_apply_of_a_private_case_class_typed_before_its_companion() {
    let plat = "package p\nabstract class Plat { this: Conf.type =>\n  \
                def default: Conf = { val a: Any = 2; apply(1, a) }\n}\n";
    let conf = "package p\nfinal case class Conf private (n: Int, a: Any)\nobject Conf extends Plat {\n  \
                def apply(n: Int, a: Any): Conf = new Conf(1 << n, a)\n  \
                def apply(n: Int, a: String): Conf = apply(n, a: Any)\n}\n";
    assert_same_output("private-apply", &[("Plat.scala", plat), ("Conf.scala", conf)]);
}

#[test]
fn derives_in_the_code_of_type_check_errors() {
    let codec = "package p\nimport scala.compiletime.*\nimport scala.deriving.Mirror\ntrait Codec[A]\n\
                 object Codec:\n  inline def derived[A]: Codec[A] = inline summonInline[Mirror.Of[A]] match\n    \
                 case m: Mirror.SumOf[A] => error(\"no codec\")\n";
    let errors = "package p\nobject Errors:\n  \
                  val all = compiletime.testing.typeCheckErrors(\"enum E derives Codec { case A, B }\")\n";
    let other = "package p\nobject Other:\n  def body: Int = { val x = 1; x + 1 }\n";
    let files = [("Codec.scala", codec), ("Errors.scala", errors), ("Other.scala", other)];
    assert_same_output("checked-code", &files);
}

#[test]
fn records_the_hash_of_an_inline_method_of_another_group_alike() {
    let inner = "package p\nimport scala.quoted.*\nobject Inner:\n  \
                 def before(using Quotes): Expr[Int] = '{ ${ Expr(1) } + ${ Expr(2) } }\n  \
                 def impl(using Quotes): Expr[Int] = '{ 3 }\n  inline def f: Int = ${ impl }\n";
    let outer = "package p\nobject Outer:\n  inline def g: Int = Inner.f\n";
    assert_same_output("inline-hash", &[("Inner.scala", inner), ("Outer.scala", outer)]);
}

#[test]
fn marks_the_java_enums_another_group_matches_on_alike_in_every_process() {
    let files = [
        ("A.scala", "package p\nclass A { def s: Thread.State = null }\n"),
        (
            "B.scala",
            "package p\nclass B { def f(x: Thread.State): Int = x match { case Thread.State.NEW => 1; case _ => 2 } }\n",
        ),
        (
            "C.scala",
            "package p\nimport java.util.Map.Entry\nclass C { def e(x: Entry[Int, Int]): Int = x.getKey }\n",
        ),
        (
            "D.scala",
            "package p\nclass D { def l = java.util.Locale.Category.DISPLAY; def s: Thread.State = Thread.State.NEW }\n",
        ),
    ];
    assert_same_output_in("java-enums", &files, [1, 2, 4], &[]);
}

#[test]
fn orders_the_constants_of_a_jdk_enum_by_the_references_of_all_files() {
    let files = [
        (
            "A.scala",
            "package p\nimport java.time.DayOfWeek\nobject A:\n  def day: DayOfWeek = DayOfWeek.FRIDAY\n",
        ),
        (
            "B.scala",
            "package p\nimport java.time.DayOfWeek\nimport scala.deriving.Mirror\nobject B:\n  \
             inline def labels(using m: Mirror.SumOf[DayOfWeek]) = compiletime.constValueTuple[m.MirroredElemLabels]\n  \
             def all = labels\n  def ordinal = summon[Mirror.SumOf[DayOfWeek]].ordinal(A.day)\n",
        ),
    ];
    assert_same_output_in("jdk-enum-order", &files, [1, 2, 2], &[]);
}

#[test]
fn counts_the_warnings_not_shown_after_those_of_all_phases() {
    let deprecated = "package w\nobject D { @deprecated(\"x\", \"1\") def d = 1 }\n";
    let user = |name: &str| {
        format!(
            "package w\nobject {name} {{\n  def f = D.d\n  \
             def g(a: Int): Int = {{ List(a).foreach(i => return i); 3 }}\n}}\n"
        )
    };
    let (e, f) = (user("E"), user("F"));
    let files = [("D.scala", deprecated), ("E.scala", e.as_str()), ("F.scala", f.as_str())];
    let stderr = assert_same_stderr("warning-count", &files, &[]);
    let last = stderr.lines().last().expect("a warning");
    assert!(last.contains("there were 2 deprecation warnings"), "{stderr}");
}

/// The time a refused run may take.
const REFUSED_WITHIN: Duration = Duration::from_secs(120);

/// A file whose group refuses it.
const REFUSED: (&str, &str) = ("R.scala", "package p\nobject R:\n  val r: Int = missing\n");

/// Compiles `files`, one of which is refused, on `cp` in `processes` processes, and returns the
/// sorted lines of stderr; asserts that the run ends in time, fails and writes nothing.
fn refusals(name: &str, files: &[(&str, &str)], cp: &[PathBuf], processes: u16) -> Vec<String> {
    let (dir, paths) = sources(&format!("{name}-{processes}"), files);
    let out = dir.join("out");
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    cp.iter().for_each(|entry| _ = command.arg("--cp").arg(entry));
    command.args(["--no-javac", "--processes", &processes.to_string(), "-d"]).arg(&out).args(&paths);
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    let mut child = command.spawn().expect("running scivolo-jvm");
    let start = Instant::now();
    while child.try_wait().expect("a status").is_none() {
        if start.elapsed() > REFUSED_WITHIN {
            let _ = child.kill();
            panic!("{name}: {processes} processes do not end");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let run = child.wait_with_output().expect("the output");
    assert_eq!(run.status.code(), Some(1), "{name}: {processes}");
    assert!(self::files(&out).is_empty(), "{name}: {processes}");
    let mut lines: Vec<String> = String::from_utf8_lossy(&run.stderr)
        .replace(&format!("{name}-{processes}"), name)
        .lines()
        .map(str::to_owned)
        .collect();
    lines.sort();
    lines
}

#[test]
fn reports_the_refusals_of_every_group_when_one_refuses_first() {
    let files = [
        (
            "A.scala",
            "package p\nfinal case class Conf private (n: Int, a: Any)\n\
             object Conf extends Plat { @annotation.targetName(\"t\") type U = Int; def apply(n: Int): Conf = new Conf(1 << n, 0) }\n",
        ),
        (
            "B.scala",
            "package p\nabstract class Plat { @annotation.targetName(\"t\") type T = Int; def default = 1 }\n",
        ),
        (
            "Main.scala",
            "package p\nobject Main:\n  @annotation.targetName(\"t\") type V = Int\n  def main(a: Array[String]): Unit =\n    println(Conf.default)\n    println(Conf(3))\n",
        ),
    ];
    let one = refusals("refusals", &files, &[], 1);
    assert_eq!(one.len(), 3, "{one:?}");
    assert_eq!(one, refusals("refusals", &files, &[], 3));
}

#[test]
fn reports_a_refusal_once_beside_a_group_that_accepts() {
    let files = [REFUSED, PROGRAM[0], PROGRAM[1]];
    let one = refusals("refusal-accepted", &files, &[], 1);
    assert_eq!(one.len(), 1, "{one:?}");
    assert_eq!(one, refusals("refusal-accepted", &files, &[], 3));
}

#[test]
fn reports_a_refusal_once_beside_a_group_that_leaves_the_run_to_one_process() {
    let files = [
        REFUSED,
        (
            "A.scala",
            "package p\nimport java.time.DayOfWeek\nobject A:\n  def day: DayOfWeek = DayOfWeek.FRIDAY\n",
        ),
        (
            "B.scala",
            "package p\nimport java.time.DayOfWeek\nimport scala.deriving.Mirror\nobject B:\n  \
             def ordinal = summon[Mirror.SumOf[DayOfWeek]].ordinal(A.day)\n",
        ),
    ];
    let one = refusals("refusal-over", &files, &[], 1);
    assert_eq!(one.len(), 1, "{one:?}");
    assert_eq!(one, refusals("refusal-over", &files, &[], 3));
}

/// Compiles the library of macros `text`, a file, and returns its class directory.
fn macro_library(name: &str, text: &str) -> PathBuf {
    let (dir, paths) = sources(name, &[("L.scala", text)]);
    let library = compile(&dir, &paths, 1);
    assert!(library.status.success(), "{}", String::from_utf8_lossy(&library.stderr));
    dir.join("out-1")
}

#[test]
fn names_a_group_whose_process_ends_without_a_message() {
    let lib = "package lib\nimport scala.quoted.*\nobject Dies:\n  \
               def end(using Quotes): Expr[Int] = { System.exit(3); Expr(1) }\n  \
               inline def dies: Int = ${ end }\n";
    let cp = [macro_library("dies-library", lib)];
    let dying = ("D.scala", "package p\nobject D:\n  def d: Int = lib.Dies.dies\n");
    let accepted = ("E.scala", "package p\nobject E\n");
    let line = |lines: &[String], of: &str| lines.iter().filter(|l| l.contains(of)).count();

    let alone = refusals("dies", &[dying, accepted], &cp, 2);
    assert_eq!(
        (alone.len(), line(&alone, "group 0/2 ended unexpectedly: exit status: 3")),
        (1, 1),
        "{alone:?}"
    );

    let beside = refusals("refusal-dies", &[REFUSED, dying, accepted], &cp, 3);
    let found = (beside.len(), line(&beside, "R.scala"), line(&beside, "ended unexpectedly: exit status: 3"));
    assert_eq!(found, (2, 1, 1), "{beside:?}");
}

#[test]
fn shows_macros_the_retained_bodies_of_another_group() {
    let lib = "package lib\nimport scala.quoted.*\nobject Trees:\n  \
               def shown[T: Type](using Quotes): Expr[String] =\n    import quotes.reflect.*\n    \
               Expr(TypeRepr.of[T].typeSymbol.declaredMethod(\"f\").map(_.tree.show).mkString)\n  \
               inline def f[T]: String = ${ shown[T] }\n";
    let cp = [macro_library("retained-library", lib)];
    let user = "//> using option -Yretain-trees\npackage p\nobject B:\n  def b: String = lib.Trees.f[A]\n";
    let files = [("A.scala", "package p\nclass A:\n  def f: Int = 1 + 41\n"), ("B.scala", user)];
    assert_same_output_in("retained", &files, [1, 2], &cp);
}

#[cfg(unix)]
#[test]
fn gives_a_macro_that_reads_stdin_its_end_in_every_process() {
    let lib = "package lib\nimport scala.quoted.*\nobject Reads:\n  \
               def next(using Quotes): Expr[Int] = Expr(System.in.read())\n  \
               inline def read: Int = ${ next }\n";
    let cp = [macro_library("reads-library", lib)];
    let files = [
        ("D.scala", "package p\nobject D:\n  def d: Int = lib.Reads.read\n"),
        ("E.scala", "package p\nobject E\n"),
    ];
    assert_same_output_in("reads", &files, [1, 2], &cp);
}

#[test]
fn sees_the_children_of_sealed_classes_and_enums_defined_in_bodies_of_another_group() {
    let shapes = "package p\nsealed trait Shape\ncase object Dot extends Shape\n\
                  object Shapes:\n  def line(n: Int): Shape =\n    case class Line(n: Int) extends Shape\n    Line(n)\n  \
                  def other: Shape = new Shape {}\n\
                  enum Color:\n  case Red, Green\n  case Mix(a: Color, b: Color)\n";
    let user = "package p\nobject Use:\n  def f(s: Shape): Int = s match\n    case Dot => 1\n  \
                def g(c: Color): Int = c match\n    case Color.Red => 1\n    case Color.Mix(_, _) => 2\n";
    let stderr = assert_same_stderr("sealed-children", &[("Shapes.scala", shapes), ("Use.scala", user)], &[]);
    assert!(stderr.contains("It would fail on pattern case: _: p.Shape"), "{stderr}");
    assert!(stderr.contains("It would fail on pattern case: Green"), "{stderr}");
}

#[test]
fn refuses_children_of_a_sealed_class_of_another_file_alike_in_every_process() {
    let sealed = ("S.scala", "package p\nsealed trait S\ncase object A extends S\n");
    let object = "package p\nobject B:\n  def b: S =\n    case object Inner extends S\n    Inner\n";
    let anonymous = "package p\nobject C:\n  def c: S = new S {}\n";
    let files = [sealed, ("B.scala", object), ("C.scala", anonymous)];
    for processes in [1, 3] {
        let refused = refusals("sealed-elsewhere", &files, &[], processes).join("\n");
        for at in ["B.scala:4:16", "C.scala:3:13"] {
            let error = format!("{at}: Cannot extend sealed trait S in a different source file");
            assert_eq!(refused.matches(&error).count(), 1, "{processes}: {refused}");
        }
    }
}

#[test]
fn infers_the_types_of_members_of_another_group_from_classes_in_their_bodies() {
    let defs = "package p\nimport scala.reflect.Selectable\n\
                trait Named { def name: String }\nobject Hide:\n  opaque type Id = Int\n  \
                def id(n: Int): Id = n\n  extension (i: Id) def text: String = i.toString\n\
                object Defs:\n  def explicit: Named = new Named { def name = \"e\" }\n  \
                val anonymous = new Named with Selectable { def name = \"a\"; val more: Int = 2 }\n  \
                def structural = new Selectable { def size: Int = 3; def id: Hide.Id = Hide.id(4) }\n  \
                def local =\n    class L(val n: Int) extends Named { def name = n.toString }\n    L(5)\n  \
                val opaque = Hide.id(6)\n";
    let user = "package p\nimport Hide.text\nobject Use:\n  \
                val a = Defs.anonymous\n  def m = Defs.anonymous.more\n  val s = Defs.structural\n  \
                def size = s.size\n  def id = s.id.text\n  val l = Defs.local\n  def name = l.name\n  \
                val o = Defs.opaque\n  def text = o.text\n  val e = Defs.explicit\n";
    assert_same_output("inferred", &[("Defs.scala", defs), ("Use.scala", user)]);
}

#[test]
fn counts_the_warnings_not_shown_of_all_groups_in_the_report() {
    let deprecated = "package w\nobject D { @deprecated(\"x\", \"1\") def d = 1 }\n";
    let e = "package w\nobject E { def f: Int = D.d; def g = D.d }\n";
    let f = "package w\nobject F { val f: Int = D.d }\n";
    let files = [("D.scala", deprecated), ("E.scala", e), ("F.scala", f)];
    assert_same_output("warning-count-report", &files);
    let stderr = assert_same_stderr("warning-count-typed", &files, &[]);
    assert!(stderr.contains("there were 3 deprecation warnings"), "{stderr}");
}

#[test]
fn counts_a_warning_of_a_body_another_group_asks_for_once() {
    let user = |name: &str| format!("package w\nobject {name} {{ def u: String = A.g }}\n");
    let (c, b) = (user("C"), user("B"));
    let defs = "package w\nobject I { given c: Conversion[Int, String] = _.toString }\n\
                object A { import I.c; def g = { val t: String = 3; t } }\n";
    let files = [("C.scala", c.as_str()), ("A.scala", defs), ("B.scala", b.as_str())];
    let stderr = assert_same_stderr("warning-count-forced", &files, &[]);
    assert!(stderr.contains("there was 1 feature warning"), "{stderr}");
}

/// Runs the process of group `group` of 2 of the files `paths`, answers what it tells as if the
/// other group accepted its files without telling any name, and counts the times it asks for the
/// names of all, once per typing; with whether it leaves the run to one process.
fn name_exchanges(dir: &Path, paths: &[PathBuf], group: usize) -> (usize, bool) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    command.args([&format!("--file-group={group}/2"), "--no-javac", "-d"]).arg(dir.join("out")).args(paths);
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = command.spawn().expect("running scivolo-jvm");
    let (Some(mut answers), Some(told)) = (child.stdin.take(), child.stdout.take()) else {
        panic!("no pipes")
    };
    let (mut exchanges, mut alone) = (0, false);
    for line in BufReader::new(told).lines() {
        let line = line.expect("a line");
        exchanges += usize::from(line.contains("scivolo: group names"));
        alone |= line.contains("scivolo: one process");
        writeln!(answers, "{line}").expect("an answer");
    }
    assert_eq!(child.wait().expect("a status").success(), !alone, "group {group}");
    (exchanges, alone)
}

#[test]
fn leaves_a_run_to_one_process_after_one_typing() {
    let day = "package p\nimport java.time.DayOfWeek\nobject A:\n  def day: DayOfWeek = DayOfWeek.FRIDAY\n";
    let mirror = "package p\nimport java.time.DayOfWeek\nimport scala.deriving.Mirror\nobject B:\n  \
                  def ordinal = summon[Mirror.SumOf[DayOfWeek]].ordinal(A.day)\n";
    let (dir, paths) = sources("typings", &[("A.scala", day), ("B.scala", mirror)]);
    let exchanges = [0, 1].map(|group| name_exchanges(&dir, &paths, group));
    assert_eq!(exchanges, [(1, true), (1, false)]);
}

#[test]
fn accepts_erased_values_of_another_group() {
    let erased = "package p\nimport language.experimental.erasedDefinitions\nclass Proof\nerased given Proof = Proof()\n\
                  object E:\n  erased val e: Proof = Proof()\n  \
                  given can: CanThrow[java.io.IOException] = new CanThrow[java.io.IOException]\n";
    let user = "package p\nimport language.experimental.erasedDefinitions\nobject U:\n  \
                def f(using erased p: Proof): Int = 1\n  def g: Int = f\n";
    assert_same_output("erased", &[("E.scala", erased), ("U.scala", user)]);
}

#[test]
fn accepts_type_arguments_of_a_class_completed_later_in_another_group() {
    let given = "package p\nsealed abstract class ToInt[N <: Nat]:\n  def apply(): Int\n\
                 object ToInt:\n  given ToInt[Zero] {\n    def apply() = 0\n  }\n";
    let nat = "package p\ntrait Nat:\n  type N <: Nat\nclass Zero extends Nat:\n  type N = Zero\n";
    assert_same_output("later-bound", &[("A.scala", given), ("B.scala", nat)]);
}

#[test]
fn orders_the_warnings_of_the_end_of_the_run_as_one_process() {
    let feature = "package w\nobject A:\n  implicit def conv(n: Int): String = n.toString\n  class Case\n  class CASE\n";
    let deprecated =
        "package w\nobject B:\n  @deprecated(\"x\", \"1\") def d = 1\nobject C { def e: Int = B.d }\n";
    let user = "package w\nobject D:\n  def f: Int = B.d\n  implicit def conv(n: Int): String = n.toString\n";
    let files = [("A.scala", feature), ("B.scala", deprecated), ("D.scala", user)];
    let stderr = assert_same_stderr("run-end", &files, &[]);
    let at = |text: &str| stderr.find(text).unwrap_or_else(|| panic!("no {text}: {stderr}"));
    assert!(at("Generated class") < at("feature warning"), "{stderr}");
    assert!(at("feature warning") < at("deprecation warning"), "{stderr}");
}

#[test]
fn infers_the_result_a_jdk_method_gives_alike_beside_another_group() {
    let int = "class IntArrays extends scala.math.Ordering[Array[Int]] {\n  def compare(x: Array[Int], y: Array[Int]) = ???\n}\n";
    let any = "class AnyArrays[N] extends scala.math.Ordering[Array[N]] {\n  def compare(x: Array[N], y: Array[N]) = ???\n}\n";
    assert_same_output("jdk-result", &[("A.scala", any), ("B.scala", int)]);
}

#[test]
fn leaves_the_static_methods_of_a_jdk_class_out_of_the_api_of_a_subclass() {
    let worker = "package t\nclass W extends Thread:\n  override def run(): Unit = ()\n";
    let user = "package t\nobject B:\n  def cancel(): Boolean = Thread.interrupted()\n  def pad: Int = 1\n  \
                def more: Int = 2\n";
    assert_same_output("statics", &[("A.scala", worker), ("B.scala", user)]);
    let report = records(&root().join("tmp/jvm-test/processes-statics/report-1.tsv"));
    assert!(!report.iter().any(|r| r.starts_with("def\tinterrupted")), "{report:?}");
}
