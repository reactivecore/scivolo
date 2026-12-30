//! Several sources compiled as one unit: each sees the definitions of the others, and errors
//! name the file they are in.

mod snippet;

use snippet::{dump, jars};
use std::path::Path;
use syntax::config::Config;
use syntax::source::SourceFile;
use tasty::Universe;

#[test]
fn sources_refer_to_each_other_and_errors_name_their_file() {
    let Some(jars) = jars() else { return };
    let compile = |a: &str, b: &str| {
        let sources = [SourceFile::new("a.scala", a), SourceFile::new("b.scala", b)];
        let mut u = Universe::open(&jars).unwrap();
        lower::compile_sources(&mut u, &sources, Config::from_options(&[]), None)
            .map(|(files, _)| files.into_iter().map(|f| f.name).collect::<Vec<_>>())
            .map_err(|r| r.what)
    };
    let a = "object A { def f: Int = B.g + 1 }";
    let names = compile(a, "object B { def g: Int = 2; def h: Int = A.f }").expect("compiled");
    assert!(names.contains(&"A".to_owned()) && names.contains(&"B".to_owned()), "{names:?}");
    let error = compile(a, "object B { def g: Int = \"s\" }").expect_err("a type error");
    assert!(error.starts_with("type errors:") && error.contains("b.scala:1:"), "{error}");
    let error = compile("sealed trait S", "class C extends S").expect_err("a sealed parent");
    assert!(
        error.contains("b.scala:1:6: Cannot extend sealed trait S in a different source file"),
        "{error}"
    );
    let error = compile("import scala.language.`3.0-migration`\nobject A", "object B");
    assert!(error.expect_err("source version 3.0-migration").contains("source version 3.0-migration"));
    let a = "import scala.language.`3.7`\nobject A { def f = B.g }";
    compile(a, "import scala.language.implicitConversions\nobject B { def g = 1 }")
        .expect("per-file imports");
    let a = "object A { def f = V(1, 2) }";
    let v = "case class V private (a: Int, b: Int)\nobject V { def apply(a: Int, b: Int): V = new V(a, b) }";
    compile(a, v).expect("the companion's apply replaces the private synthetic one");
}

#[test]
fn top_level_definitions_of_a_package_in_two_files_conflict() {
    let Some(jars) = jars() else { return };
    let compile = |a: &str, b: &str| {
        let sources = [SourceFile::new("a.scala", a), SourceFile::new("b.scala", b)];
        let mut u = Universe::open(&jars).unwrap();
        lower::compile_sources(&mut u, &sources, Config::from_options(&[]), None)
            .map(|_| ())
            .map_err(|r| r.what)
    };
    let rejected = [
        (
            "def f(x: Int) = 1",
            "def f(x: String) = 2\ndef g = f(1)",
            "b.scala:2:4: f is already defined as method f in a.scala\n\nNote that overloaded methods",
        ),
        ("val v = 1", "def v = 2", "b.scala:2:4: v is already defined as value v in a.scala"),
        ("object O", "def O = 1", "b.scala:2:4: O is already defined as object O in a.scala"),
        (
            "class C",
            "def C = 3",
            "b.scala:2:4: C clashes with class C in a.scala; the two must be defined together",
        ),
        (
            "class C",
            "object C",
            "b.scala:2:0: C clashes with class C in a.scala; the two must be defined together",
        ),
        (
            "object C",
            "trait C",
            "a.scala:2:0: C clashes with trait C in b.scala; the two must be defined together",
        ),
        ("trait C", "object C", "a.scala:2:6: p.C and p.C produce classes that overwrite one another"),
        ("case class C()", "object C", "b.scala:2:0: C is already defined as object C in a.scala"),
        ("class C", "type C", "b.scala:2:5: C is already defined as class C in a.scala"),
        (
            "given Int = 1",
            "given Int = 2",
            "b.scala:2:6: given_Int is already defined as given instance given_Int in a.scala",
        ),
        (
            "package object q { def k = 1 }",
            "package q {\n  def k = 2\n}",
            "b.scala:3:6: k is already defined as method k in a.scala",
        ),
        (
            "object O { def f = 1 }\nexport O.f",
            "def f = 2",
            "a.scala:3:9: f is already defined as method f in b.scala",
        ),
        ("package q\nclass D", "def q = 1", "b.scala:2:4: q is already defined as package p.q in package p"),
    ];
    for (a, b, error) in rejected {
        let (a, b) = (format!("package p\n{a}"), format!("package p\n{b}"));
        let got = compile(&a, &b).expect_err(&b);
        assert!(got.contains(error), "{a} / {b}: {got}");
    }
    compile("package p\ndef f(x: Int) = 1", "package p\nclass D\nobject D\ndef g = f(1)")
        .expect("no conflict");
    for z in ["trait Z", "abstract class Z"] {
        compile("package object p { def Z: Z = null }", &format!("package p\n{z}")).expect(z);
    }
    compile("package p\ndef f(x: Int) = 1\ndef f(x: String) = 2", "package q\ndef f = 3").expect("one group");
    let one = SourceFile::new("one.scala", "package p\nclass C\ndef C = 3");
    let mut u = Universe::open(&jars).unwrap();
    let got = lower::compile_sources(&mut u, &[one], Config::from_options(&[]), None)
        .map(|_| ())
        .map_err(|r| r.what);
    assert!(
        got.expect_err("a class and a term").contains("one.scala:3:4: C clashes with class C in one.scala")
    );
}

#[test]
fn qualified_protected_members_are_read_inside_their_qualifier_without_accessors() {
    let Some(jars) = jars() else { return };
    let m = SourceFile::new("m.scala", "package p.q\nclass M(protected[p] var elems: Array[Long])");
    let u = SourceFile::new("u.scala", "package p.r\nobject U { def f(m: p.q.M) = m.elems.length }");
    let u = dump(&jars, &[m, u], "p.r.U$");
    assert!(!u.contains("protected$"), "{u}");
    let c = "package p.q\nclass C { protected[C] def s = 1 }\nobject C { def f(c: C) = c.s }\n\
             object O { protected[O] def t = 2 }\nclass O { def g = O.t }";
    let c = SourceFile::new("c.scala", c);
    for name in ["p.q.C$", "p.q.O"] {
        let d = dump(&jars, std::slice::from_ref(&c), name);
        assert!(!d.contains("protected$"), "the qualifier's companion: {d}");
    }
}

#[test]
fn imports_are_typed_only_when_their_selectors_may_name_what_is_looked_up() {
    let Some(jars) = jars() else { return };
    let a = SourceFile::new("a.scala", "object A { def g = p.V.f }");
    let p = "package p\nimport p.T.X\nimport q.D\nimport q.E\nobject T extends D { class X }\n\
             object V { def f: E = new E {} }";
    let q = SourceFile::new("q.scala", "package q\ntrait D\ntrait E");
    let a = dump(&jars, &[a, SourceFile::new("p.scala", p), q], "A$");
    assert!(a.contains("@p.V$"), "{a}");
    let a = SourceFile::new("a.scala", "object A { val x = B.h }");
    let b = "import scala.collection.mutable.ListBuffer\nobject B { def h = ListBufer }";
    let mut u = Universe::open(&jars).unwrap();
    let sources = [a, SourceFile::new("b.scala", b)];
    let error = lower::compile_sources(&mut u, &sources, Config::from_options(&[]), None).err().unwrap().what;
    assert!(
        error.contains("Not found: ListBufer - did you mean ListBuffer?"),
        "an untyped import's hint: {error}"
    );
}

#[test]
fn a_refused_file_leaves_out_itself_and_the_files_needing_it() {
    let Some(jars) = jars() else { return };
    let sources = [
        SourceFile::new("a.scala", "object A { def f: Int = 1 }"),
        SourceFile::new("b.scala", "object B { def g: Int = \"s\" }"),
        SourceFile::new("c.scala", "object C { def h: Int = B.g + A.f }"),
        SourceFile::new("d.scala", "import scala.language.`3.0-migration`\nobject D"),
        SourceFile::new("e.scala", "import scala.language.`3.0-migration`\nobject E"),
        SourceFile::new("f.scala", "object F { def f = { var i = 0; i += 1; i } }"),
    ];
    let mut open = || Universe::open(&jars).unwrap();
    let isolated = lower::compile_sources_isolated(&mut open, &sources, Config::from_options(&[]), None)
        .unwrap_or_else(|r| panic!("{}", r.what));
    let names: Vec<String> = isolated.out.into_iter().map(|f| f.name).collect();
    assert!(names.contains(&"A".to_owned()) && !names.iter().any(|n| n.starts_with(['B', 'C'])), "{names:?}");
    assert!(names.contains(&"F".to_owned()), "an assignment operator beside another file's error: {names:?}");
    let refused: Vec<&str> = isolated.refused.iter().map(|r| r.file.as_str()).collect();
    assert_eq!(refused, ["d.scala", "e.scala", "b.scala", "c.scala"]);
    assert!(isolated.refused[3].refusal.what.contains("c.scala:1:"), "{}", isolated.refused[3].refusal.what);
}

#[test]
fn refusals_after_typing_are_collected_from_all_files_at_once() {
    let Some(jars) = jars() else { return };
    let deferred = |o: &str| {
        format!(
            "trait T{o} {{ inline def f: Int }}\nobject {o} {{ inline def g(t: T{o}) = t.f; def h(t: T{o}) = g(t) }}"
        )
    };
    let sources = [
        SourceFile::new("a.scala", "object A { def f = ${ ??? } }".to_owned()),
        SourceFile::new("b.scala", deferred("B")),
        SourceFile::new("c.scala", deferred("C")),
        SourceFile::new("d.scala", "object D { def h: Int = 1 }".to_owned()),
        SourceFile::new("e.scala", "object E { def h: Int = \"s\" }".to_owned()),
    ];
    let mut attempts = 0;
    let mut open = || {
        attempts += 1;
        Universe::open(&jars).unwrap()
    };
    let isolated = lower::compile_sources_isolated(&mut open, &sources, Config::from_options(&[]), None)
        .unwrap_or_else(|r| panic!("{}", r.what));
    let refused: Vec<&str> = isolated.refused.iter().map(|r| r.file.as_str()).collect();
    assert_eq!(refused, ["a.scala", "b.scala", "c.scala", "e.scala"]);
    assert!(
        isolated.refused[2].refusal.what.contains("deferred inline"),
        "{}",
        isolated.refused[2].refusal.what
    );
    assert!(isolated.out.iter().any(|f| f.name == "D$"));
    assert_eq!(attempts, 2);
}

#[test]
fn refusals_of_fully_defined_types_leave_out_each_file_they_lie_in() {
    let Some(jars) = jars() else { return };
    let skolem = |p: &str| {
        format!(
            "package {p}
trait Ctx[F[_]]
trait Mon[F[_]]:
  type Context <: Ctx[F]
object Mon:
  type Aux[F[_], C <: Ctx[F]] = Mon[F] {{ type Context = C }}
class Wrap[F[_], C <: Ctx[F]](using val am: Mon.Aux[F, C]):
  transparent inline def apply[T](inline expr: C ?=> T): F[T] = inner[F, T, C](am, expr)
transparent inline def inner[F[_], T, C <: Ctx[F]](inline am: Mon.Aux[F, C], inline expr: C ?=> T): F[T] = ???
transparent inline def doIt[F[_]](using am: Mon[F]) = new Wrap(using am)
class Pair[A, B]
class PairCtx[E] extends Ctx[[A] =>> Pair[E, A]]
class PairMon[E] extends Mon[[A] =>> Pair[E, A]]:
  type Context = PairCtx[E]
given pm[E]: Mon[[A] =>> Pair[E, A]] = new PairMon[E]
object Test:
  val r = doIt[[A] =>> Pair[String, A]] {{ 42 }}
"
        )
    };
    let sources = [
        SourceFile::new("a.scala", skolem("a")),
        SourceFile::new("b.scala", skolem("b")),
        SourceFile::new("c.scala", "object C { def h: Int = 1 }".to_owned()),
    ];
    let mut attempts = 0;
    let mut open = || {
        attempts += 1;
        Universe::open(&jars).unwrap()
    };
    let isolated = lower::compile_sources_isolated(&mut open, &sources, Config::from_options(&[]), None)
        .unwrap_or_else(|r| panic!("{}", r.what));
    let refused: Vec<&str> = isolated.refused.iter().map(|r| r.file.as_str()).collect();
    assert_eq!(refused, ["a.scala", "b.scala"]);
    assert!(isolated.out.iter().any(|f| f.name == "C$"));
    assert_eq!(attempts, 2);
}

#[test]
fn library_java_classes_redefined_and_lifted_classes_in_units() {
    let Some(jars) = jars() else { return };
    let dump = |sources: &[SourceFile], name: &str| dump(&jars, sources, name);
    let a = SourceFile::new("a.scala", "package p\nobject A { val x = new Object {} }");
    let anon = dump(&[a, SourceFile::new("b.scala", "package p\nclass B")], "p.A$$anon$1");
    assert_eq!(anon.matches("class @p.A$$anon$1").count(), 1, "{anon}");
    let unit = SourceFile::new("j.scala", "object J { def f(): Object = scala.runtime.BoxedUnit.UNIT }");
    assert!(dump(&[unit], "J$").contains("ret unit"));
    let boxed_unit = SourceFile::new(
        "u.scala",
        "package scala.runtime\nclass BoxedUnit extends java.io.Serializable\nobject BoxedUnit { def UNIT = ??? }",
    );
    let native = SourceFile::new(
        "n.scala",
        "package scala.scalanative.runtime\nobject BoxedUnit extends scala.runtime.BoxedUnit",
    );
    let class = dump(&[boxed_unit, native], "scala.runtime.BoxedUnit");
    assert!(class.contains("class @scala.runtime.BoxedUnit : @java.lang.Object\n"), "{class}");
    let statics = SourceFile::new(
        "s.scala",
        "package scala.runtime\nobject Statics { def mix(hash: Int, data: Int): Int = hash ^ data }",
    );
    let mirror = dump(&[statics], "scala.runtime.Statics");
    assert!(
        mirror.contains("class @scala.runtime.Statics : @java.lang.Object\n") && mirror.contains("mix"),
        "{mirror}"
    );
    let a = "class A { var r = Array(1)\n def f = r(0) += 1\n def g = for { t <- Option(1); (x, y) = (t, t) } yield x + y }";
    let b = "object B { def h(p: (Int, Int, Int)) = { val (a, b, c) = p; a + b + c } }";
    let b = dump(&[SourceFile::new("a.scala", a), SourceFile::new("b.scala", b)], "B$");
    assert!(b.contains("\"$2$\"") && !b.contains("\"$3$\""), "{b}");
    let a = SourceFile::new("a.scala", "object A { def f = p.Lib.f; def s = new p.S with p.T }");
    let b = "package p\nimport q.O.*\nobject x\ntrait T\nclass S { self: T => }\nobject Lib { transparent inline def f: Any = x }";
    let c = SourceFile::new("c.scala", "package q\nobject O { object x; trait T }");
    let a = dump(&[a, SourceFile::new("b.scala", b), c], "A$");
    assert!(a.contains("@p.x$") && !a.contains("@q.O$x$"), "{a}");
}

#[test]
fn files_of_a_unit_lower_as_alone() {
    let Some(jars) = jars() else { return };
    let dumps = |sources: &[SourceFile]| {
        let mut u = Universe::open(&jars).unwrap();
        let (files, _) = lower::compile_sources(&mut u, sources, Config::from_options(&[]), None)
            .unwrap_or_else(|r| panic!("{}", r.what));
        let (mut caches, mut pool) = (nir::Caches::default(), nir::Pool::default());
        let mut out: Vec<(String, String)> = files
            .iter()
            .map(|f| {
                let defs = nir::Reader::new(&f.bytes, &mut caches, &mut pool).unwrap().all().unwrap();
                let dump = defs.iter().map(|d| nir::show::defn_with_debug_info(&pool, d));
                (f.name.clone(), dump.collect::<Vec<_>>().join("\n"))
            })
            .collect();
        out.sort();
        out
    };
    let same = |a: &str, b: &str| {
        let (a, b) = (|| SourceFile::new("a.scala", a), || SourceFile::new("b.scala", b));
        let mut alone = dumps(&[a()]);
        alone.extend(dumps(&[b()]));
        alone.sort();
        assert_eq!(dumps(&[a(), b()]), alone);
    };
    let file = |o: &str| {
        format!(
            "case class P{o}(a: Int, b: String)\nobject {o} {{ var r = Array(1)\n def i = r(0) += 1\n \
             def f = List(1, 2).map(_ + 1).filter(_ > 1)\n def t = (8, 9)._1\n \
             def g = for {{ (x, y) <- Option((1, 2)) }} yield x\n \
             lazy val z = 1\n def l = {{ lazy val y = 2; y }}\n def n = new Object {{ override def toString = \"n\" }}\n \
             def m(x: Any) = x match {{ case P{o}(a, _) => a; case _ => 0 }}\n \
             def k(n: Int) = {{ class L {{ lazy val v = n; def f = List(1).map(_ + v) }}; new L().f }}\n \
             @annotation.tailrec def t(k: Int): Int = if k == 0 then 0 else t(k - 1)\n \
             def c = summon[deriving.Mirror.ProductOf[P{o}]].fromProduct((1, \"s\")) }}"
        )
    };
    same(&file("A"), &file("B"));
    same(&["import scala.language.`2.13`\n", &file("A")].concat(), &file("B"));
}

#[test]
fn empty_package_definitions_and_top_level_packages_shadow_root_imports() {
    let Some(jars) = jars() else { return };
    let a = "object Thread { def apply(s: String) = s }\nclass Record(val n: Int)";
    let b = "package p\nobject B { def f = io.Top.n }";
    let c = "object C { def f = Thread(\"x\"); def g = new Record(1).n; def h = io.Top.n + p.B.f }";
    let io = SourceFile::new("io.scala", "package io\nobject Top { def n = 1 }");
    let sources =
        [SourceFile::new("a.scala", a), SourceFile::new("b.scala", b), SourceFile::new("c.scala", c), io];
    let c = dump(&jars, &sources, "C$");
    assert!(c.contains("@Thread$") && c.contains("@Record") && c.contains("@io.Top$"), "{c}");
    assert!(!c.contains("@java.lang.Thread") && !c.contains("@java.lang.Record"), "{c}");
    assert!(dump(&jars, &sources, "p.B$").contains("@io.Top$"));
}

#[test]
fn empty_package_givens_are_not_seen_from_a_named_package() {
    let Some(jars) = jars() else { return };
    let a = "given Ordering[String] = Ordering.String.reverse\nobject E { def o = summon[Ordering[String]] }";
    let b = "package p\nobject P { def o = summon[Ordering[String]] }";
    let sources = [SourceFile::new("a.scala", a), SourceFile::new("b.scala", b)];
    let e = dump(&jars, &sources, "E$");
    assert!(e.contains("@a$package$"), "{e}");
    let p = dump(&jars, &sources, "p.P$");
    assert!(!p.contains("@a$package$") && p.contains("@scala.math.Ordering$String$"), "{p}");
}

/// javalib's `StringBuilder.getChars` is called as the JDK's, which `AbstractStringBuilder`
/// declares and JDK 21's `StringBuilder` has only as a synthetic bridge.
#[test]
fn calls_of_members_the_jdk_inherits_skip_its_bridges() {
    let Some(jars) = jars() else { return };
    let text = "object G { def f(b: java.lang.StringBuilder, a: Array[Char]) = b.getChars(0, 1, a, 0) }";
    let g = dump(&jars, &[SourceFile::new("g.scala", text)], "G$");
    assert!(
        g.contains("call[(@java.lang.AbstractStringBuilder, int, int, array[char], int) => unit]"),
        "{g}"
    );
}

#[test]
fn array_branches_in_reference_contexts() {
    let Some(jars) = jars() else { return };
    let source = SourceFile::new(
        "arrays.scala",
        "object Arrays { def f(c: Boolean, a: Array[Int], b: Array[Int]): AnyRef = if c then a else b; \
         def g(a: Array[String]): AnyRef = try a catch { case _: Exception => a }; \
         def h(c: Boolean, a: Array[Int], b: Array[String]): AnyRef = if c then a else b; \
         def k(c: Boolean): Any = if c then Array(1) else \"s\" }",
    );
    let mut u = Universe::open(&jars).unwrap();
    lower::compile(&mut u, &source, &[]).expect("array branches lower");
}

#[test]
fn default_alignment_is_emitted_on_fields() {
    let Some(jars) = jars() else { return };
    let mut u = Universe::open(&jars).unwrap();
    let source =
        SourceFile::new("align.scala", "@scala.scalanative.annotation.align class A { var x: Long = 0L }");
    let files = lower::compile(&mut u, &source, &[]).unwrap();
    let (mut caches, mut pool) = (nir::Caches::default(), nir::Pool::default());
    let mut reader = nir::Reader::new(&files[0].bytes, &mut caches, &mut pool).unwrap();
    let defns = reader.all().unwrap();
    assert!(
        defns.iter().any(|d| d.attrs.iter().any(|a| matches!(a, nir::Attr::Align { size: -1, group: None })))
    );
    let mut u = Universe::open(&jars).unwrap();
    let source = SourceFile::new(
        "align.scala",
        "@scala.scalanative.annotation.align(64) class A { var x: Long = 0L }",
    );
    assert!(lower::compile(&mut u, &source, &[]).err().unwrap().what.contains("with arguments"));
}

#[test]
fn reads_an_extern_field_from_the_library() {
    let Some(jars) = jars() else { return };
    let source = SourceFile::new(
        "extern.scala",
        "import scala.scalanative.posix.unistd.*\n\
         object E { def recv: scala.scalanative.posix.unistd.type = { println(\"receiver\"); scala.scalanative.posix.unistd }; \
         def read = recv.environ; def imported = environ; def write = { recv.environ = null } }",
    );
    let dump = dump(&jars, &[source], "E$");
    assert_eq!(dump.matches("load[ptr]").count(), 2, "{dump}");
    assert_eq!(dump.matches("store[ptr]").count(), 1, "{dump}");
    assert!(dump.contains("::extern environ"), "{dump}");
    assert_eq!(dump.matches("recv()").count(), 1, "{dump}");
}

#[test]
fn extern_vararg_declarations() {
    let Some(jars) = jars() else { return };
    let source = SourceFile::new(
        "varargs.scala",
        "import scala.scalanative.unsafe.*\n@extern object libc { def printf(f: CString, xs: CVarArg*): CInt = extern }",
    );
    let mut u = Universe::open(&jars).unwrap();
    let files = lower::compile(&mut u, &source, &[]).unwrap();
    let (mut caches, mut pool) = (nir::Caches::default(), nir::Pool::default());
    let mut reader =
        nir::Reader::new(&files.iter().find(|f| f.name == "libc$").unwrap().bytes, &mut caches, &mut pool)
            .unwrap();
    let defs = reader.all().unwrap();
    assert!(defs.iter().any(|d| match d.kind {
        nir::DefnKind::Declare { ty } => pool.is_variadic(ty),
        _ => false,
    }));
    let source = SourceFile::new(
        "erased.scala",
        "import language.experimental.erasedDefinitions\nimport scala.scalanative.unsafe.*\n@extern object C { def f(erased x: Int, xs: CVarArg*): CInt = extern }",
    );
    let mut u = Universe::open(&jars).unwrap();
    lower::compile(&mut u, &source, &[]).expect("erased parameters do not count in the extern signature");
}

#[test]
fn replacing_a_class_of_package_scala_keeps_the_library_traits_uninitialized() {
    let Some(mut jars) = jars() else { return };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    jars.push(root.join("ref/libs/test-interface_native0.5_3-0.5.13.jar"));
    let replacements = [
        "package scala.scalajs.reflect\npackage object annotation { type T = Int }",
        "package scala.util.hashing\nclass ByteswapHashing[T]",
    ];
    for replacing in replacements {
        let replacing = SourceFile::new("replacing.scala", replacing);
        let case_class = SourceFile::new("c.scala", "case class C(x: Int)");
        let dump = dump(&jars, &[replacing, case_class], "C");
        assert!(!dump.contains("@scala.Product::$init$"), "{dump}");
    }
}

#[test]
fn a_static_object_assigned_to_a_captured_variable_is_loaded_at_the_end_of_the_left_side() {
    let Some(jars) = jars() else { return };
    let source = SourceFile::new(
        "t.scala",
        "object R { class V; object A extends V }\n\
         object T { def f(): Unit = { var v: R.V = null; def g() = { v = R.A }; g() } }",
    );
    let dump = dump(&jars, &[source], "T$");
    let column = "object T { def f(): Unit = { var v: R.V = null; def g() = { v".len();
    assert!(dump.contains(&format!("t.scala:1:{column}\n")), "{dump}");
}

#[test]
fn reflective_instantiation_refuses_constructor_parameters_without_a_class() {
    let Some(jars) = jars() else { return };
    for param in ["Nothing", "Null", "scala.scalanative.runtime.RawPtr", "scala.scalanative.runtime.RawSize"]
    {
        let source = SourceFile::new(
            "p.scala",
            format!(
                "@scala.scalanative.reflect.annotation.EnableReflectiveInstantiation trait P\n\
                 class C(x: {param}) extends P"
            ),
        );
        let mut u = Universe::open(&jars).unwrap();
        let refusal = lower::compile(&mut u, &source, &[]).err().expect("a refusal").what;
        assert!(refusal.contains("reflective instantiation"), "{refusal}");
    }
}

#[test]
fn arguments_checked_before_a_selection_take_no_fresh_names() {
    let Some(jars) = jars() else { return };
    let source = SourceFile::new(
        "o.scala",
        "class M { def send(ep: String, id: Int)(msg: String): Unit = () }\n\
         class F { def run(f: String => Unit): Unit = () }\n\
         object O { def ep = \"\"; def go(m: M, f: F, id: Int) = f.run(m.send(ep, id)) }",
    );
    let dump = dump(&jars, &[source], "O$");
    assert!(dump.contains("ep$1") && !dump.contains("ep$2"), "{dump}");
}

#[test]
fn library_static_members_and_annotated_switch_selectors() {
    let Some(mut jars) = jars() else { return };
    jars.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libs/jdk-stubs.jar"));
    let source = SourceFile::new(
        "statics.scala",
        "object S { def now = java.time.Instant.ofEpochMilli(1L); \
         def f(c: Char): Int = (c: @scala.annotation.switch) match { case 'a' => 1; case 'b' => 2; case 'c' => 3; case _ => 4 } }",
    );
    let dump = dump(&jars, &[source], "S$");
    assert!(dump.contains("@java.time.Instant::static ofEpochMilli(long)"), "{dump}");
    assert!(dump.contains("switch"), "{dump}");
}

#[test]
fn javalib_names_members_of_jdk_classes_scala_native_renames() {
    let Some(mut jars) = jars() else { return };
    let jdk = jars.len()..jars.len() + 1;
    jars.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libs/jdk-stubs.jar"));
    let source = SourceFile::new(
        "loader.scala",
        "package java.lang\nclass Loader { def name: String = this.getClass().getName() }",
    );
    let mut u = Universe::open(&jars).unwrap();
    u.set_jdk_jars(jdk);
    u.set_javalib_sources();
    let refusal = lower::compile(&mut u, &source, &[]).err().map(|r| r.what);
    assert_eq!(refusal, None, "java.lang.Class is public as the JDK's");
}

/// In javalib's build, a class whose javalib parents initialize nothing has a stable constructor,
/// as dotty's `setStableConstructor` gives it from the parents' trees.
#[test]
fn javalib_classes_extending_javalib_classes_without_inits_have_stable_constructors() {
    let source = "package java.io\nclass Filtered(protected var out: OutputStream) extends OutputStream {\n  \
                  override def write(b: Int): Unit = out.write(b)\n}";
    let Some(stable) = javalib_constructor_is_stable(source, "java.io", "Filtered") else { return };
    assert!(stable, "Filtered's constructor is stable");
}

/// In javalib's build, a class extending a JDK class javalib does not define, a JDK stub standing
/// for the JDK's class file, has no stable constructor, as a class file's class is not `NoInits`.
#[test]
fn javalib_classes_extending_jdk_stub_classes_have_unstable_constructors() {
    let source = "package java.lang.invoke\nclass Site extends CallSite {\n  \
                  def getTarget(): MethodHandle = null\n}";
    let Some(stable) = javalib_constructor_is_stable(source, "java.lang.invoke", "Site") else { return };
    assert!(!stable, "Site's constructor is not stable");
}

/// javalib 0.5.13's sources call `Duration.toNanos` and scala-library's `BoxesRunTime`, which the
/// JDK stubs declare.
#[test]
fn javalib_sources_see_duration_to_nanos_and_boxes_run_time() {
    let source = "package java.lang\nobject Uses {\n  \
                  def nanos(d: java.time.Duration): scala.Long = d.toNanos()\n  \
                  def boxed(b: scala.Boolean): AnyRef = scala.runtime.BoxesRunTime.boxToBoolean(b)\n}";
    javalib_compiled(source);
}

/// nativelib 0.5.13's sources, which see the JDK stubs ahead of the library, call `Character`'s
/// surrogate methods and `Thread.interrupt`.
#[test]
fn nativelib_sources_see_surrogates_and_interrupt() {
    let Some(jars) = jars() else { return };
    let stubs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libs/jdk-stubs.jar");
    let jars = [&[stubs][..], &jars].concat();
    let source = SourceFile::new(
        "nativelib.scala",
        "package scala.scalanative.runtime\nobject Uses {\n  \
         def high(c: Char): Boolean = Character.isHighSurrogate(c)\n  \
         def point(h: Char, l: Char): Int = if Character.isLowSurrogate(l) then Character.toCodePoint(h, l) else 0\n  \
         def stop(): Unit = Thread.currentThread().interrupt()\n}",
    );
    let mut u = Universe::open(&jars).unwrap();
    u.set_jdk_jars(0..1);
    lower::compile(&mut u, &source, &[]).map_err(|r| r.what).unwrap();
}

/// The universe that compiled `source` in javalib's build, panicking on a refusal; none without
/// the library.
fn javalib_compiled(source: &str) -> Option<Universe> {
    let mut jars = jars()?;
    let jdk = jars.len()..jars.len() + 1;
    jars.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libs/jdk-stubs.jar"));
    let source = SourceFile::new("javalib.scala", source);
    let mut u = Universe::open(&jars).unwrap();
    u.set_jdk_jars(jdk);
    u.set_javalib_sources();
    lower::compile(&mut u, &source, &[]).map_err(|r| r.what).unwrap();
    Some(u)
}

/// Whether class `class` of package `package`, compiled from `source` in javalib's build, has a
/// stable constructor; none without the library.
fn javalib_constructor_is_stable(source: &str, package: &str, class: &str) -> Option<bool> {
    let mut u = javalib_compiled(source)?;
    let class = u.package(package).and_then(|p| u.decl(p, class).ok()).unwrap()[0];
    let constructor = u.decl(class, "<init>").unwrap()[0];
    Some(u.symbol(constructor).flags.has(tasty::tags::STABLE))
}

const LEGACY_UNAPPLY: &str = "package legacy
case class Wrap[T](t: T)
class Dummy
trait Functor[F[_]]
object M {
  type Apply[T[_]] = T[Dummy]
  type Unapply[F[_[_]], T] = T match { case Wrap[Apply[a]] => F[a] }
  val f: Unapply[Functor, Wrap[List[Dummy]]] = new Functor[List] {}
}";

#[test]
fn match_types_reduce_by_the_rules_of_the_code_at_hand() {
    let Some(jars) = jars() else { return };
    let mut u = Universe::open(&jars).unwrap();
    let sources = [SourceFile::new("a.scala", LEGACY_UNAPPLY)];
    let cfg = Config::from_options(&["-source:3.3"]);
    lower::compile_sources(&mut u, &sources, cfg, None).map_err(|r| r.what).unwrap();
    let m = u.package("legacy").and_then(|p| u.decl(p, "M$").ok()).unwrap();
    let m = *m.iter().find(|&&c| u.symbol(c).kind == tasty::Kind::Class).unwrap();
    let unapply = u.decl(m, "Unapply").unwrap()[0];
    let unapply = u.intern_type(tasty::Type::Sym(None, unapply));
    let (functor, wrap, dummy) =
        (u.class_ref("legacy.Functor"), u.class_ref("legacy.Wrap"), u.class_ref("legacy.Dummy"));
    let list = u.class_ref("scala.collection.immutable.List");
    let list_dummy = u.intern_applied(list, &[dummy]);
    let scrutinee = u.intern_applied(wrap, &[list_dummy]);
    let t = u.intern_applied(unapply, &[functor, scrutinee]);

    assert_eq!(u.modes.match_type_rules, tasty::MatchTypeRules::Spec, "the 3.3 unit's rules left behind");
    assert_eq!(u.try_normalize(t), None, "a 3.9 reduction of a pattern outside SIP-56");
    u.modes.match_type_rules = tasty::MatchTypeRules::Legacy;
    let reduced = u.try_normalize(t).map(|r| u.show(r));
    assert!(reduced.is_some_and(|r| r.contains("Functor") && r.contains("List")), "a 3.3 reduction");
    u.modes.match_type_rules = tasty::MatchTypeRules::Both;
    u.budgets.reductions_exhausted = false;
    assert_eq!(u.try_normalize(t), None, "differing rules refused");
    assert!(u.budgets.reductions_exhausted);

    let dummy_class = u.class_symbol(dummy).unwrap();
    for _ in 0..2 {
        assert_eq!(u.base_type(t, dummy_class), None);
    }
    u.budgets.reductions_exhausted = false;
    assert_eq!(u.base_type(t, dummy_class), None);
    assert!(u.budgets.reductions_exhausted, "a remembered base type hides the refused reduction");
}

#[test]
fn an_alias_refused_in_an_earlier_unit_does_not_refuse_the_next() {
    let Some(jars) = jars() else { return };
    let mut u = Universe::open(&jars).unwrap();
    u.budgets.aliases_exhausted = true;
    u.budgets.alias_depth = 3;
    let sources = [SourceFile::new("a.scala", "object A { type T = Int; val x: T = 1 }\n")];
    lower::compile_sources(&mut u, &sources, Config::from_options(&[]), None).map_err(|r| r.what).unwrap();
    assert!(!u.budgets.aliases_exhausted);
}

#[test]
fn overloads_of_the_library_see_aliases_of_the_unit_not_yet_completed() {
    let Some(jars) = jars() else { return };
    let aliases = "package scala.scalanative\npackage object unsafe {\n  type CInt = Int\n  \
                   type CVoidPtr = Ptr[?]\n  type CSize = unsigned.USize\n}";
    let call = "import scala.scalanative.unsafe.{CSize, Ptr}\nobject T {\n  \
                def f(p: Ptr[Byte], n: CSize) = scala.scalanative.runtime.ffi.memset(p, 0, n)\n}";
    let sources = [SourceFile::new("t.scala", call), SourceFile::new("unsafe.scala", aliases)];
    let t = dump(&jars, &sources, "T$");
    assert!(t.contains("unbox[@scala.scalanative.unsigned.USize]") && t.contains("extern memset"), "{t}");
}

#[test]
fn inline_accessors_of_members_of_another_file_take_their_offset_in_their_own_file() {
    let Some(jars) = jars() else { return };
    let p = SourceFile::new("p.scala", "package p\n\nclass P {\n  private[p] def raw: Int = 1\n}\n");
    let c = SourceFile::new("c.scala", "package p\n\ntrait C {\n  inline def f(x: P): Int = x.raw\n}\n");
    let c = dump(&jars, &[c, p], "p.C");
    let accessor = &c[c.find("inline$raw$i1").expect("the accessor")..];
    assert!(accessor.contains("@ c.scala:3:17"), "{accessor}");
}

#[test]
fn inline_accessors_at_an_offset_past_their_file_end_stay_in_their_file() {
    let Some(jars) = jars() else { return };
    let p = format!("package p\n\n// {}\nclass P {{\n  private[p] def raw: Int = 1\n}}\n", "x".repeat(80));
    let p = SourceFile::new("p.scala", p);
    let c = SourceFile::new("c.scala", "package p\n\ntrait C {\n  inline def f(x: P): Int = x.raw\n}\n");
    let c = dump(&jars, &[c, p], "p.C");
    let accessor = &c[c.find("inline$raw$i1").expect("the accessor")..];
    assert!(accessor.contains("@ c.scala:5:0") && !accessor.contains("@ p.scala"), "{accessor}");
}

#[test]
fn discarded_values_leave_the_other_files_definitions_uncompleted() {
    let Some(jars) = jars() else { return };
    let a = "package p\nobject A {\n  def f(): Unit = 1\n  def g(): Unit = 2\n  def h(): Unit = 3\n}\n";
    let c = "package p\nclass marker extends scala.annotation.StaticAnnotation\nobject C {\n  \
             import Impl.*\n  opaque type BL[T] = Impl.BL\n  def make[T]: BL[T] = Impl.mk()\n  \
             @marker private object Impl {\n    type BL = Int\n    def mk(): BL = 1\n  }\n}\n";
    for order in [["a.scala", "c.scala"], ["c.scala", "a.scala"]] {
        let sources = order.map(|name| SourceFile::new(name, if name == "a.scala" { a } else { c }));
        dump(&jars, &sources, "p.C$");
    }
}

#[test]
fn selectable_fields_complete_the_case_class_of_a_later_file() {
    let Some(jars) = jars() else { return };
    let use_ = "type UnOption[T] = T match {\n  case Option[x] => x\n  case _ => T\n}\n\
                trait Rep[T] { def ===(rep: Rep[T]): Boolean = true }\n\
                object Rep { given lift[T]: Conversion[T, Rep[T]] = _ => new Rep[T] {} }\n\
                class Path[T] extends Selectable with Rep[T] {\n  \
                type Fields = NamedTuple.Map[NamedTuple.From[UnOption[T]], Path]\n  \
                def selectDynamic(name: String): Path[?] = new Path[Any]\n}\n\
                object U { def current(p: Path[Grant], userId: String): Boolean = p.userId === userId }\n";
    let tables = "case class Grant(grantId: Int, userId: String)\n";
    let sources = [SourceFile::new("use.scala", use_), SourceFile::new("tables.scala", tables)];
    let u = dump(&jars, &sources, "U$");
    assert!(u.contains("selectDynamic"), "{u}");
}

#[test]
fn overloads_see_the_type_members_their_prefix_overrides() {
    let Some(jars) = jars() else { return };
    let a = "package p\nabstract class BB extends Buf {\n  \
             def put(i: Int, src: BB) = Gen[BB](this).put(i, src)\n  private[p] type BT = BB\n}\n";
    let b = "package p\nabstract class Buf {\n  private[p] type BT >: this.type <: Buf\n}\n\
             final class Gen[B <: Buf](val self: B) extends AnyVal {\n  import self._\n  \
             def put(i: Int, src: BT): BT = src\n  def put(i: Int, src: Array[Int]): BT = self\n}\n\
             object Gen { def apply[B <: Buf](self: B): Gen[B] = new Gen(self) }\n";
    for order in [["a.scala", "b.scala"], ["b.scala", "a.scala"]] {
        let sources = order.map(|name| SourceFile::new(name, if name == "a.scala" { a } else { b }));
        let bb = dump(&jars, &sources, "p.BB");
        assert!(bb.contains("put$extension(p.Buf, int, p.Buf)"), "{bb}");
    }
}

#[test]
fn quotes_under_capture_checking_see_only_their_own_files_function_types() {
    let Some(jars) = jars() else { return };
    let a = "import language.experimental.captureChecking\nimport scala.quoted.*\n\
             object A { def one(using Quotes): Expr[Int] = '{ 1 } }\n";
    let b = "object B { val f: Int => Int = x => x }\n";
    dump(&jars, &[SourceFile::new("a.scala", a), SourceFile::new("b.scala", b)], "A$");
}

#[test]
fn quotes_under_capture_checking_are_refused_by_what_their_file_writes() {
    let Some(jars) = jars() else { return };
    let header = "import language.experimental.captureChecking\nimport scala.quoted.*\n";
    let a = "object A { def one(using Quotes) = '{ 1 } }\n";
    let b = "object B {\n  def two(using Quotes): Expr[Int] = A.one\n  def three(using Quotes) = '{ 3 }\n  \
             val f: Int => Int = x => x\n  def four(using Quotes) = '{ 4 }\n}\n";
    let c = "object C {\n  def twice(x: Int) = x * 2\n  val g = List(1).map(twice)\n  \
             val r = new Runnable { def run() = () }\n  val h = List(1).map(_ + 1)\n  \
             def five(using Quotes) = '{ 5 }\n  def six(using Quotes) = A.one\n  \
             def seven(using Quotes) = '{ 7 }\n}\n";
    let (a, b, c) = (("a.scala", a), ("b.scala", b), ("c.scala", c));

    for order in [[a, b, c], [c, b, a], [b, a, c]] {
        let sources = order.map(|(name, text)| SourceFile::new(name, format!("{header}{text}")));
        let mut open = || Universe::open(&jars).unwrap();
        let isolated = lower::compile_sources_isolated(&mut open, &sources, Config::from_options(&[]), None)
            .unwrap_or_else(|r| panic!("{}", r.what));

        let refused: Vec<&str> = isolated.refused.iter().map(|r| r.file.as_str()).collect();
        assert_eq!(refused, ["b.scala"]);
        let what = &isolated.refused[0].refusal.what;
        assert!(what.contains("quote in a file with capture sets"), "{what}");
        assert!(["A$", "C$"].iter().all(|o| isolated.out.iter().any(|f| f.name == *o)));
    }
}

#[test]
fn wildcards_are_captured_by_a_type_box_of_the_unit() {
    let Some(jars) = jars() else { return };
    let a = "object A { def f(x: Any) = x.asInstanceOf[Array[?]].iterator.take(1) }\n";
    let b = "package scala.runtime\nimport language.experimental.captureChecking\n\
             final abstract class TypeBox[-L <: U, +U] { type CAP >: L <: U }\n";
    dump(&jars, &[SourceFile::new("a.scala", a), SourceFile::new("b.scala", b)], "A$");
}

#[test]
fn parents_of_library_classes_see_the_units_aliases() {
    let Some(jars) = jars() else { return };
    let a = "package scala\nobject E { def g: java.lang.RuntimeException = new java.util.NoSuchElementException(\"x\") }\n";
    let b = "package object scala {\n  type Throwable = java.lang.Throwable\n  type Exception = java.lang.Exception\n  \
             type RuntimeException = java.lang.RuntimeException\n}\n";
    dump(&jars, &[SourceFile::new("a.scala", a), SourceFile::new("b.scala", b)], "scala.E$");
}

#[test]
fn scala_library_units_complete_the_aliases_library_classes_refer_to() {
    let Some(jars) = jars() else { return };
    let a = "package scala\ntrait E {\n  @throws[NoSuchElementException]\n  def next(): Int\n}\n";
    let b = "package object scala {\n  type Throwable = java.lang.Throwable\n  type Exception = java.lang.Exception\n  \
             type RuntimeException = java.lang.RuntimeException\n  \
             type NoSuchElementException = java.util.NoSuchElementException\n}\n";
    let mut u = Universe::open(&jars).unwrap();
    u.set_same_run_jar(0);
    let sources = [SourceFile::new("a.scala", a), SourceFile::new("b.scala", b)];
    lower::compile_sources(&mut u, &sources, Config::from_options(&[]), None).map_err(|r| r.what).unwrap();
}

#[test]
fn tuples_are_pair_children_by_their_offsets_in_their_own_files() {
    let Some(jars) = jars() else { return };
    let pair = "package scala\nsealed trait Tuple extends Product\nsealed trait NonEmptyTuple extends Tuple\n\
                sealed abstract class *:[+H, +T <: Tuple] extends NonEmptyTuple\nobject *:\n";
    let tuple = |n: usize, header: &str| {
        let params = (1..=n).map(|i| format!("+T{i}")).collect::<Vec<_>>().join(", ");
        let fields = (1..=n).map(|i| format!("_{i}: T{i}")).collect::<Vec<_>>().join(", ");
        let types = (1..=n).map(|i| format!("T{i}")).collect::<Vec<_>>().join(", ");
        format!(
            "package scala\n{header}final case class Tuple{n}[{params}]({fields}) extends Product{n}[{types}]\n"
        )
    };
    let sources = [
        SourceFile::new("Tuple.scala", pair),
        SourceFile::new("Tuple20.scala", tuple(20, &"\n".repeat(50))),
        SourceFile::new("Tuple21.scala", tuple(21, "")),
    ];
    let mut u = Universe::open(&jars).unwrap();
    u.set_same_run_jar(0);
    let (files, _) = lower::compile_sources(&mut u, &sources, Config::from_options(&[]), None)
        .map_err(|r| r.what)
        .unwrap();
    let pair = files.iter().find(|f| f.name == "scala.$times$colon$").expect("`*:`'s companion");
    let (mut caches, mut pool) = (nir::Caches::default(), nir::Pool::default());
    let defs = nir::Reader::new(&pair.bytes, &mut caches, &mut pool).unwrap().all().unwrap();
    let shown: String = defs.iter().map(|d| nir::show::defn_with_debug_info(&pool, d)).collect();
    let at = |n: usize| shown.find(&format!("is[@scala.Tuple{n}]")).unwrap_or_else(|| panic!("{shown}"));
    assert!(at(21) < at(20), "{shown}");
}

#[test]
fn type_check_errors_see_the_parameters_of_their_own_file_only_and_refusals_name_it() {
    const TEXT: &str = "value milliseconds is not a member of";
    let Some(jars) = jars() else { return };
    let checks = |code: &str| {
        format!(
            "import scala.compiletime.testing.typeCheckErrors\n\
             object A {{ def e = typeCheckErrors(\"{code}\") }}"
        )
    };
    let missing = checks("new java.lang.Object().milliseconds");
    let compile = |a: &str, b: &str| {
        let sources = [SourceFile::new("a.scala", a), SourceFile::new("b.scala", b)];
        let mut open = || Universe::open(&jars).unwrap();
        let isolated = lower::compile_sources_isolated(&mut open, &sources, Config::from_options(&[]), None);
        let isolated = isolated.unwrap_or_else(|r| panic!("{}", r.what));
        let refused: Vec<String> =
            isolated.refused.iter().map(|r| format!("{}: {}", r.file, r.refusal.what)).collect();
        let listed = |f: &lower::NirFile| String::from_utf8_lossy(&f.bytes).matches(TEXT).count();
        let listed: usize = isolated.out.iter().map(listed).sum();
        (isolated.out.into_iter().map(|f| f.name).collect::<Vec<_>>(), refused, listed)
    };
    let (names, refused, _) = compile(&missing, "object B { def f(n: Int)(using s: String) = n }");
    assert!(refused.is_empty() && names.contains(&"A$".to_owned()), "{refused:?} {names:?}");
    let (names, refused, _) = compile(&missing, "object B { given s: String = \"s\" }");
    assert!(refused.is_empty() && names.contains(&"A$".to_owned()), "{refused:?} {names:?}");
    let conversion =
        "object B { class W { def milliseconds = 1 }; given c: Conversion[Object, W] = _ => new W }";
    let (names, refused, listed) = compile(&missing, conversion);
    assert!(refused.is_empty() && names.contains(&"A$".to_owned()), "{refused:?} {names:?}");
    assert_eq!(listed, 1);
    let (names, refused, _) = compile(&checks("List(1).map(_.foo).map(_.bar)"), conversion);
    let [refused] = &refused[..] else { panic!("{refused:?}") };
    assert!(refused.starts_with("a.scala: ") && refused.contains("at a.scala:2:"), "{refused}");
    assert!(names.contains(&"B$".to_owned()), "{names:?}");
}

#[test]
fn methods_returning_an_object_are_stable_paths() {
    let Some(jars) = jars() else { return };
    let a = "package p\nobject A { object N { class Q }; @inline def M = N }\n";
    let b = "package p\nimport A.M\nobject B {\n  val x: Option[M.type] = None\n  \
             def f(a: Any) = a match { case M => 1; case _ => 2 }\n  def g = new M.Q\n}\n";
    let b = dump(&jars, &[SourceFile::new("a.scala", a), SourceFile::new("b.scala", b)], "p.B$");
    assert!(b.contains("@p.A$N$Q"), "{b}");
}
