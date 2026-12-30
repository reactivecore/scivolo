//! Classes of one file that extend or use classes of a file suspended for a macro of the run
//! (#1500). The expected outputs are dotty 3.9.0's.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The macros of the programs, in M.scala.
const MACROS: &str = "import scala.quoted.*
object M {
  def i(x: Expr[Int])(using Quotes): Expr[Int] = x
  inline def m(inline x: Int): Int = ${ i('x) }
}
";

/// A definition whose macro call suspends the file it is added to.
const CALLER: &str = "class Caller { def k = M.m(7) }\n";

/// A program: the definitions of T.scala, which [`CALLER`] suspends, those of A.scala that extend
/// or use them, the statements of its `main`, and what it prints.
struct Program {
    name: &'static str,
    suspended: &'static str,
    kept: &'static str,
    main: &'static str,
    prints: &'static str,
}

const PROGRAMS: &[Program] = &[
    Program {
        name: "values",
        suspended: "trait T1 { val x = 3; var y = 4; val (p, q) = (1, 2) }
trait T2 { val s: { def z: Int } = new { def z = 5 }; val u: Int | String = 1; val f: Int => Int = _ + 1 }",
        kept: "class E1 extends T1
class E2 extends T2 { def r = f(1) }",
        main: "val e = E1(); e.y += 1; println((e.x, e.y, e.p, e.q, E2().u, E2().r))",
        prints: "(3,5,1,2,1,2)\n",
    },
    Program {
        name: "lazies",
        suspended: "trait T1 { val x = 3; lazy val l = x + 2; object O { val n = x + 1; class I { val z = n } } }
trait P1(val a: Int, b: Int) { val sum = a + b }
trait C1 { final val c = 3; final val d: Int = 4; private val h = 5; private var i = 6; def inc = { i += 1; h + i } }",
        kept: "class E1 extends T1 { def f = new O.I().z }
class E3 extends P1(1, 2) with C1",
        main: "val e = E1(); println((e.l, e.O.n, e.f)); println((E3().sum, E3().c, E3().d, E3().inc))",
        prints: "(5,4,4)\n(3,3,4,12)\n",
    },
    Program {
        name: "between",
        suspended: "trait T0 { val z = 1 }
trait T1 extends T0 { val x = 3 }
abstract class A1 extends T1 { val a = 4 }",
        kept: "trait Mid extends T1 { val mid = x + z }
class E1 extends Mid
class E2 extends A1
object E3 extends T0 { val o = new T1 { override val x = 8 } }",
        main: "println((E1().mid, E2().x, E2().z, E2().a, E3.z, E3.o.x))",
        prints: "(4,3,1,4,1,8)\n",
    },
    Program {
        name: "members",
        suspended: "trait Ge[A] { def p(a: A): A; var v: A; val w: A }
trait Tn { @scala.annotation.targetName(\"tt\") val x = 3; given a: List[Int] = List(x); protected val t = 9 }",
        kept: "class E1 extends Ge[Int] { def p(a: Int) = a; var v = 3; val w = 4 }
class E2 extends Tn { def g = List(1).map(_ => t) }",
        main: "val g: Ge[Int] = E1(); g.v = 7; println((g.p(1), g.v, g.w, E2().x, E2().a, E2().g))",
        prints: "(1,7,4,3,List(3),List(9))\n",
    },
    Program {
        name: "outer",
        suspended: "class O(val o: Int) { class I(val i: Int) { def s = o + i }; trait J { def j = o } }",
        kept: "class E1 extends O(1) { class K extends I(2) with J }
object P extends O(3) { object Q extends I(4) with J }",
        main: "val e = E1(); val z = new O(8); println((new e.K().s, new e.K().j, P.Q.s, P.Q.j, new z.I(1).s))",
        prints: "(3,1,7,3,9)\n",
    },
    Program {
        name: "supers",
        suspended: "class Ba { def f = 1 }
trait S1 extends Ba { override def f = super.f + 10 }
trait S2 extends Ba { override def f = super.f * 2; class In { def g = S2.super.f } }
trait T1 { def r(x: Int): Int; val k = 5 }",
        kept: "class E1 extends Ba with S1 with S2
object S { val a: T1 = x => x + 1 }",
        main: "val e = E1(); println((e.f, new e.In().g, S.a.r(1), S.a.k))",
        prints: "(22,11,2,5)\n",
    },
    Program {
        name: "inline",
        suspended: "trait T1 { private val x = 3; inline def y = x; protected val pr = 4; inline def z = pr }
object In { private def f(i: Int) = i + 4; inline def a(i: Int) = f(i) }
class V(val v: Int) extends AnyVal { def p(o: Int) = v + o }
object C { def h(a: Int): String ?=> Int = a + summon[String].length }",
        kept: "class E1 extends T1 { def f = (In.a(1), y, z); def g(v: V) = v.p(1); def h = C.h(1)(using \"ab\") }",
        main: "println((E1().f, E1().g(V(3)), E1().h))",
        prints: "((5,3,4),4,3)\n",
    },
    Program {
        name: "sealed",
        suspended: "sealed trait Se
case class Sa(i: Int, j: Int = 2) extends Se
object Se { case object Sb extends Se }
enum Co { case R, G }",
        kept: "import scala.deriving.Mirror
class E1 {
  def f = (summon[Mirror.SumOf[Se]].ordinal(Se.Sb), summon[Mirror.ProductOf[Sa]].fromProduct((4, 5)))
  def g(s: Se) = s match { case Sa(i, j) => i + j; case Se.Sb => 0 }
  def c(c: Co) = c match { case Co.R => 1; case Co.G => 2 }
}",
        main: "println((E1().f, E1().g(Sa(1)), E1().c(Co.G)))",
        prints: "((1,Sa(4,5)),3,2)\n",
    },
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Writes `sources` into tmp/jvm-test/suspended-`name`, emptied first.
fn write_sources(name: &str, sources: &[(&str, &str)]) -> PathBuf {
    let dir = root().join("tmp/jvm-test").join(format!("suspended-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a test directory");
    for (file, text) in sources {
        std::fs::write(dir.join(file), text).expect("a source");
    }
    dir
}

/// Compiles files `files` of `dir` with options `args` into its `out`; the output's path and what
/// the compile wrote to stderr.
fn compile(dir: &Path, out: &str, args: &[&str], files: &[&str]) -> (PathBuf, String) {
    let out = dir.join(out);
    let _ = std::fs::remove_dir_all(&out);
    let mut run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    run.current_dir(dir).arg("--no-javac").args(args).arg("-d").arg(&out).args(files);
    let run = run.output().expect("running scivolo-jvm");
    let stderr = String::from_utf8_lossy(&run.stderr).into_owned();
    assert!(run.status.success(), "{dir:?} {files:?}: {stderr}");
    (out, stderr)
}

/// Runs `Main` of `out`, which prints `expected`; not without `java`.
fn prints(out: &Path, expected: &str, what: &str) {
    if Command::new("java").arg("-version").output().is_err() {
        eprintln!("no java on the PATH: not run");
        return;
    }
    let library = root().join("ref/libs/scala-library-3.9.0.jar");
    let classpath = format!("{}:{}", out.display(), library.display());
    let run = Command::new("java").args(["-Xverify:all", "-cp", &classpath, "Main"]).output().expect("java");
    assert!(run.status.success(), "{what}: {}", String::from_utf8_lossy(&run.stderr));
    assert_eq!(String::from_utf8_lossy(&run.stdout), expected, "{what}");
}

/// Lists the files of `dir`, by name, with their bytes.
fn contents(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let entries = std::fs::read_dir(dir).expect("a directory").map(|e| e.expect("an entry").path());
    let mut files: Vec<(String, Vec<u8>)> = entries
        .map(|p| {
            (
                p.file_name().expect("a name").to_string_lossy().into_owned(),
                std::fs::read(&p).expect("a file"),
            )
        })
        .collect();
    files.sort();
    files
}

/// Each program compiled in one run with its macro has the files it has compiled against the
/// compiled macro, where no file is suspended, and prints dotty's output.
#[test]
fn classes_using_suspended_files_compile_as_without_suspension() {
    for p in PROGRAMS {
        let t = format!("{}\n{CALLER}", p.suspended);
        let a = format!(
            "{}\nobject Main {{ def main(args: Array[String]): Unit = {{\n{}\n}} }}\n",
            p.kept, p.main
        );
        let dir = write_sources(p.name, &[("M.scala", MACROS), ("T.scala", &t), ("A.scala", &a)]);
        let (lib, _) = compile(&dir, "lib", &[], &["M.scala"]);
        let cp = ["--cp", lib.to_str().expect("a path")];
        let (apart, _) = compile(&dir, "apart", &cp, &["A.scala", "T.scala"]);
        let (out, _) = compile(&dir, "out", &[], &["M.scala", "A.scala", "T.scala"]);
        prints(&out, p.prints, p.name);

        let mut expected = [contents(&lib), contents(&apart)].concat();
        expected.sort();
        let found = contents(&out);
        let names = |files: &[(String, Vec<u8>)]| files.iter().map(|f| f.0.clone()).collect::<Vec<_>>();
        assert_eq!(names(&found), names(&expected), "{}", p.name);
        let differing: Vec<&String> =
            found.iter().zip(&expected).filter(|(f, e)| f != e).map(|(f, _)| &f.0).collect();
        assert!(differing.is_empty(), "{}: {differing:?} differ", p.name);
    }
}

/// The program of #1500 prints `3` in every order of its files and in two processes.
#[test]
fn values_of_a_suspended_trait_are_mixed_in_in_any_file_order() {
    let t = format!("trait T1 {{ val x = 3 }}\n{CALLER}");
    let a = "class E1 extends T1\nobject Main { def main(x: Array[String]): Unit = println(E1().x) }\n";
    let dir = write_sources("orders", &[("M.scala", MACROS), ("T.scala", &t), ("A.scala", a)]);
    let (m, t, a) = ("M.scala", "T.scala", "A.scala");
    for order in [[m, t, a], [m, a, t], [t, m, a], [t, a, m], [a, m, t], [a, t, m]] {
        for args in [&[][..], &["--processes", "2"]] {
            let (out, _) = compile(&dir, "out", args, &order);
            prints(&out, "3\n", &format!("{order:?} {args:?}"));
        }
    }
}

/// A pattern value of a suspended trait has one name in the class of a kept file and in the trait,
/// whichever of the file's patterns the typer meets first in each run (dotty's program stops with an
/// `AbstractMethodError`).
#[test]
fn pattern_values_of_a_suspended_trait_have_one_name_in_all_runs() {
    let t = format!(
        "object P {{ def pair: (Int, Int) = (1, 2) }}
object O {{ val (i, j) = P.pair }}
trait T1 {{ val (x, y) = P.pair; lazy val (v, w) = P.pair }}
trait T2 extends T1 {{ val (p, q) = {{ val (g, h) = P.pair; (h, g) }} }}
{CALLER}"
    );
    let a = "class E1 extends T1 { val z = y }
class E2 extends T2
object Main { def main(x: Array[String]): Unit = println((E1().z, E1().w, E2().p, E2().x, O.i)) }
";
    let dir = write_sources("patterns", &[("M.scala", MACROS), ("T.scala", &t), ("A.scala", a)]);
    for order in [["A.scala", "M.scala", "T.scala"], ["T.scala", "M.scala", "A.scala"]] {
        for args in [&[][..], &["--processes", "2"]] {
            let (out, _) = compile(&dir, "out", args, &order);
            prints(&out, "(2,2,2,1,1)\n", &format!("{order:?} {args:?}"));
        }
    }
}

/// A file whose only sign of reading a suspended file is code inlined from that file is suspended
/// with it, and so is not compiled without the traits it extends.
#[test]
fn files_with_code_inlined_from_a_suspended_file_are_suspended() {
    let m = "import scala.quoted.*
object M {
  def i(x: Expr[Int])(using Quotes): Expr[Int] = x
  transparent inline def t(inline x: Int): Any = ${ i('x) }
}
";
    let s = "class P { def h(k: Int): Int = k; transparent inline def p(k: Int): Any = h(k) }
object Suspended { val s = M.t(5) }
";
    let a = "object Main { def main(args: Array[String]): Unit = println(E1.x.h(2)) }
object E1 extends T1
class Reader { def r = new P().p(4) }
";
    let t = "trait T1 { val x = new P }\n";
    let dir = write_sources("inlined", &[("M.scala", m), ("S.scala", s), ("T.scala", t), ("A.scala", a)]);
    for order in [["M.scala", "S.scala", "T.scala", "A.scala"], ["A.scala", "T.scala", "S.scala", "M.scala"]]
    {
        let (out, _) = compile(&dir, "out", &[], &order);
        prints(&out, "2\n", &format!("{order:?}"));
    }
}

/// A suspended file that defines a macro for a third file, itself suspended until the third run,
/// gives its traits' values to the classes of all files; so does one whose traits the file of the
/// macro it calls extends.
#[test]
fn chains_of_suspended_files_mix_in_each_others_values() {
    let t = "import scala.quoted.*
trait T1 { val x = 3; var v = M.m(1); object O { val k = M.m(2) } }
object M2 {
  def i2(e: Expr[Int])(using Quotes): Expr[Int] = '{ $e + ${ Expr(M.m(100)) } }
  inline def m2(inline x: Int): Int = ${ i2('x) }
}
";
    let u = "trait U1 extends T1 { val u = M2.m2(1); var w = \"w\"; private val pr = 5; def getPr = pr }
class U2 extends T1 { val z = x + 1 }
";
    let a = "class E1 extends T1
class E2 extends U1 { val e = u }
class E3 extends U2 with U1
object Main { def main(x: Array[String]): Unit =
  println((E1().v, E1().O.k, E2().x, E2().e, E2().w, E2().getPr, E3().z, E3().u)) }
";
    let m = format!("{MACROS}class E0 extends T1 {{ val own = x + 1 }}\n");
    let dir = write_sources("chain", &[("M.scala", &m), ("T.scala", t), ("U.scala", u), ("A.scala", a)]);
    for order in [["M.scala", "T.scala", "U.scala", "A.scala"], ["A.scala", "U.scala", "T.scala", "M.scala"]]
    {
        let (out, _) = compile(&dir, "out", &[], &order);
        prints(&out, "(1,2,3,101,w,5,4,101)\n", &format!("{order:?}"));
    }
}

/// A search past `-Ximplicit-search-limit` that a `NotGiven` accepts refuses its file also beside a
/// suspended one.
#[test]
fn searches_past_the_limit_are_refused_beside_a_suspended_file() {
    let limited = "class A; class B; class C; class R
given a: A = A()
given b: B = B()
given c(using A, B): C = C()
given r(using C): R = R()
val x = summon[scala.util.NotGiven[R]]
";
    let dir = write_sources("limit", &[("M.scala", MACROS), ("T.scala", CALLER), ("A.scala", limited)]);
    let mut run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"));
    run.current_dir(&dir).args(["--no-javac", "--scalac-option=-Ximplicit-search-limit:2", "-d", "."]);
    let run = run.args(["M.scala", "T.scala", "A.scala"]).output().expect("running scivolo-jvm");
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success(), "{stderr}");
    assert!(stderr.contains("does not support implicit search over -Ximplicit-search-limit"), "{stderr}");
}

/// The warnings of a suspended file and of those using it come once.
#[test]
fn warnings_of_suspended_files_come_once() {
    let t = format!(
        "sealed trait S; case class S1(a: Int) extends S; case class S2(a: Int) extends S
trait T1 {{ val x = 3; def w(a: Any) = a match {{ case l: List[Int] => 1; case _ => 2 }} }}\n{CALLER}"
    );
    let a = "class E1 extends T1 { def ex(s: S) = s match { case S1(a) => a } }
object Main { def main(x: Array[String]): Unit = println((E1().x, E1().w(3), E1().ex(S1(2)))) }
";
    let dir = write_sources("warnings", &[("M.scala", MACROS), ("T.scala", &t), ("A.scala", a)]);
    let (out, stderr) = compile(&dir, "out", &[], &["M.scala", "T.scala", "A.scala"]);
    prints(&out, "(3,2,2)\n", "warnings");
    for warning in ["match may not be exhaustive", "the type test for List[Int] cannot be checked"] {
        assert_eq!(stderr.matches(warning).count(), 1, "{stderr}");
    }
}
