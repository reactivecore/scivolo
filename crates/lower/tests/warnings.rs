use std::path::Path;
use syntax::config::Config;
use syntax::diag::Level;
use syntax::source::SourceFile;
use tasty::Universe;

fn universe() -> Option<Universe> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let jars = typer::dump::library_jars(&root.join("ref/libs"));
    if !jars[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return None;
    }
    Some(Universe::open(&jars).unwrap())
}

/// The warnings of compiling `text` alone, each as its line and message.
fn warnings(u: &mut Universe, text: &str) -> Vec<(usize, String)> {
    let source = SourceFile::new("case.scala", text);
    let (_, diags) = lower::compile_with(u, &source, Config::from_options(&[]), None).unwrap();
    let line = |d: &syntax::diag::Diagnostic| text[..d.start as usize].matches('\n').count() + 1;
    diags.items.iter().map(|d| (line(d), d.message.clone())).collect()
}

/// The diagnostics a run with compiler options `options` shows of `text`, in a universe of its own,
/// each as its code and message, and the refusal of fatal warnings.
fn shown(options: &[&str], text: &str) -> (Vec<String>, Option<&'static str>) {
    let options = lower::Options::checked(options).unwrap();
    let source = SourceFile::new("case.scala", text);
    let compiled = lower::compile_with(&mut universe().unwrap(), &source, options.config, None);
    let (_, diags) = compiled.unwrap_or_else(|r| panic!("{}", r.one_line()));
    let shown = options.shown_warnings(diags, std::slice::from_ref(&source));
    let code = |d: &syntax::diag::Diagnostic| d.id.map_or("-".into(), |id| id.code.to_string());
    let messages = shown.items.iter().map(|d| format!("{} {}", code(d), d.message)).collect();
    (messages, options.fatal_refusal(&shown))
}

#[test]
fn nowarn_silences_the_warnings_of_its_definition_or_expression() {
    if universe().is_none() {
        return;
    }
    let unchecked = "import scala.annotation.nowarn
object Warned { @nowarn def g(x: Any) = x match { case l: List[Int] => 1; case _ => 2 } }
object Annotated { def h(x: Any) = (x match { case l: List[Int] => 1; case _ => 2 }): @nowarn(\"id=E092\") }
";
    assert_eq!(shown(&["-Werror"], unchecked), (Vec::new(), None));
    let unused = "import scala.annotation.nowarn\nobject Warned { @nowarn(\"cat=deprecation\") def f = 1 }\n";
    assert_eq!(shown(&["-Werror", "-Wunused:nowarn"], unused), (Vec::new(), None));
    let in_type = "import scala.annotation.nowarn\nobject Warned { def f: Unit = { 1: Int @nowarn; () } }\n";
    let warning = "E129 A pure expression does nothing in statement position";
    assert_eq!(shown(&[], in_type).0, [warning]);
    let constant = "import scala.annotation.nowarn
object Warned { final val F = \"id=E129\"; @nowarn(F) def f = 1; @nowarn(\"msg=\\\\Qa.b\\\\E\") def g = 2 }
";
    assert_eq!(shown(&["-Werror"], constant), (Vec::new(), None));
}

/// A `@nowarn` filter is the constant string its typed argument denotes; another argument is
/// warned about and silences nothing (#1298).
#[test]
fn nowarn_filters_are_constant_strings_of_the_typed_argument() {
    if universe().is_none() {
        return;
    }
    let reference = "import scala.annotation.nowarn
object Conf:
  final val Quiet = \"msg=unused\"
object Use:
  @nowarn(Conf.Quiet)
  def f(x: Int): Int = 1 + \"a\".length
  @nowarn(\"msg=\" + \"unused\")
  def g(x: Int): Int = 2
";
    assert_eq!(shown(&["-Wunused:all", "-Werror"], reference), (Vec::new(), None));
    let object = "import scala.annotation.nowarn
@deprecated case object A { def use: Any = A }
@nowarn object Test { A.use }
";
    assert_eq!(shown(&["-deprecation", "-Werror"], object), (Vec::new(), None));
    let not_constant = "import scala.annotation.nowarn
object Use:
  def t = 1
  @nowarn(t.toString)
  def f = { 1; 2 }
";
    let expected = [
        "E129 A pure expression does nothing in statement position",
        "- filter needs to be a compile-time constant string",
    ];
    assert_eq!(shown(&[], not_constant).0, expected);
}

/// The warnings of compiling `text` alone, in a universe of its own, each as `line:column` and the
/// first line of its message.
fn positioned(text: &str) -> Vec<String> {
    let source = SourceFile::new("case.scala", text);
    let compiled = lower::compile_with(&mut universe().unwrap(), &source, Config::from_options(&[]), None);
    let (_, diags) = compiled.unwrap_or_else(|r| panic!("{}", r.one_line()));
    let at = |d: &syntax::diag::Diagnostic| {
        let before = &text[..d.start as usize];
        let column = before.len() - before.rfind('\n').map_or(0, |i| i + 1);
        format!("{}:{}", before.matches('\n').count() + 1, column)
    };
    diags.items.iter().map(|d| format!("{} {}", at(d), d.message.lines().next().unwrap_or(""))).collect()
}

/// E184 is warned about in a class parent at the constructor, for a case with captures, for a
/// match type only a reduction reaches (#792), and for a `Selectable` field of a parameter (#1302).
#[test]
fn match_types_matching_no_case_warn_in_parents_captures_reductions_and_fields() {
    if universe().is_none() {
        return;
    }
    let parents = "type M[X] = X match { case Int => String }
class Box[T]
class D extends Box[M[Boolean]]
val h: Tuple.Head[EmptyTuple] = ???
";
    let no_match = |s: &str| format!("Match type reduction failed since selector {s}");
    assert_eq!(
        positioned(parents),
        [format!("3:16 {}", no_match("Boolean")), format!("4:4 {}", no_match("EmptyTuple"))]
    );
    let ctor = "type M[X] = X match { case Int => String }\nclass Box[T]\nclass J[A](using x: Int) extends Box[M[Boolean]]\n";
    assert_eq!(positioned(ctor), [format!("3:7 {}", no_match("Boolean"))]);
    let nested = "@main def Test(): Unit =
  val n: Tuple.Elem[(Int, Int), 5] = null.asInstanceOf[Tuple.Elem[(Int, Int), 5]]
  println(\"ok\")
";
    assert_eq!(positioned(nested), [format!("2:6 {}", no_match("EmptyTuple.type"))]);
    let field = "class Gen[T](vals: Map[String, Any]) extends Selectable:
  type Wrap[X] = X match
    case Int => Long
  type Fields = NamedTuple.Map[(x: T, y: Int), Wrap]
  def selectDynamic(name: String): Any = vals(name)

def viaAbstract[T](g: Gen[T]): Unit =
  val x = g.x
  println(x)

def viaStuck(g: Gen[String]): Unit =
  val x = g.x
  println(x)
";
    assert_eq!(positioned(field), [format!("12:6 {}", no_match("String"))]);
}

/// No E184 for a match type in a case of a match type that reduces to an earlier case, inside a
/// match type that does not reduce (#1309, dotty's tests/pos/10747-onnxmin.scala).
#[test]
fn match_types_in_cases_a_reduction_skips_do_not_warn() {
    if universe().is_none() {
        return;
    }
    let skipped = "sealed trait Shape
final case class #:[+H <: Int, +T <: Shape](head: H, tail: T) extends Shape
sealed trait SNil extends Shape
sealed trait INil
final case class Cons(i: Int)
type Has[I] <: Boolean = I match
  case 0 => true
type Loop[First <: Shape, Second <: Shape, Axis, I] <: Shape = First match
  case head #: tail => Has[I] match
    case true => Second match
      case h #: t => head #: tail
      case SNil => Axis match
        case INil => SNil
def concat: Loop[Int #: Shape, Int #: Shape, Cons, Int & Singleton] = ???
";
    assert_eq!(positioned(skipped), Vec::<String>::new());
}

#[test]
fn wconf_acts_on_warnings_by_code_category_and_message() {
    if universe().is_none() {
        return;
    }
    let pure = "def f(): Unit = { 1; () }\n";
    let warning = "E129 A pure expression does nothing in statement position";
    assert_eq!(shown(&["-Werror"], pure), (vec![warning.into()], Some(lower::WERROR)));
    assert_eq!(shown(&["-Werror", "-Wconf:id=E129:s"], pure), (Vec::new(), None));
    assert_eq!(shown(&["-Werror", "-Wconf:msg=pure expression:i"], pure).1, None);
    assert_eq!(shown(&["-Wconf:name=PureExpressionInStatementPosition:e"], pure).1, Some(lower::WCONF_ERROR));
    let unchecked = "object Warned { def g(x: Any) = x match { case l: List[Int] => 1; case _ => 2 } }\n";
    assert_eq!(shown(&["-Werror", "-Wconf:cat=unchecked:s"], unchecked), (Vec::new(), None));
    let assertion = "package lib:
  trait Assertion
  object Succeeded extends Assertion
  extension (x: Long) infix def should(y: Long): Assertion = Succeeded
object o3:
  import lib.should
  def main(args: Array[String]): Unit =
    val t = 3L
    t.should(4L)
    println(\"done\")
";
    let silenced = ["-Wnonunit-statement", "-Werror", "-Wconf:msg=unused value of type lib.Assertion:s"];
    assert_eq!(shown(&silenced, assertion), (Vec::new(), None));
    assert_eq!(shown(&silenced[..1], assertion).0, ["E176 unused value of type lib.Assertion"]);
}

#[test]
fn deprecated_definitions_warn_where_used_but_in_deprecated_owners() {
    if universe().is_none() {
        return;
    }
    let text = "@deprecated(\"use New\", \"2.0\") class Old
object Use { def a: Old = new Old; @deprecated(\"x\", \"1\") def in = new Old; def b = List(1).toIterator }
trait T { @deprecatedOverriding(\"no\", \"1\") def f: Int = 1 }
class C extends T { override def f = 2 }
@deprecatedInheritance(\"x\", \"1\") class D
class E extends D
class F { def g = 1 }
class G extends F { @deprecated override def g = 2 }
";
    let old = "- class Old is deprecated since 2.0: use New";
    let warnings = [
        "- overriding method f in trait T of type => Int is deprecated since 1;\n  no",
        old,
        old,
        "- method toIterator in trait IterableOnceOps is deprecated since 2.13.0: Use .iterator instead of .toIterator",
        "- inheritance from class D is deprecated (since: 1): x",
        "- method g overrides concrete, non-deprecated definition(s):\n    g",
    ];
    assert_eq!(
        shown(&["-deprecation", "-Werror"], text),
        (warnings.map(String::from).to_vec(), Some(lower::WERROR))
    );
    let summary = "- there were 7 deprecation warnings; re-run with -deprecation for details";
    assert_eq!(shown(&["-Werror"], text), (vec![summary.to_owned()], Some(lower::WERROR)));
}

/// An argument named by a parameter's `@deprecatedName` goes to that parameter, also of a library
/// method, and warns; naming a parameter whose `@deprecatedName` has no name warns (#1292).
#[test]
fn arguments_named_by_deprecated_names_warn() {
    if universe().is_none() {
        return;
    }
    let text = "def named(@deprecatedName(\"old\", \"1.1\") neu: Int) = neu
def plain(@deprecatedName x: Int) = x
def two(a: Int, @deprecatedName(\"bb\") b: Int, c: Int = 3) = a + b + c
def calls = named(old = 1) + named(neu = 2) + plain(x = 3) + two(c = 0, bb = 7, a = 1) + two(1, bb = 6)
def library = \"abc\".forall(f = _ != 'z')
class C { def member(@deprecatedName(\"g\") neu: Int => Int) = neu }
def member = new C().member(g = _ + 1)
";
    let warnings = [
        "- the parameter name old is deprecated (since 1.1): use neu instead",
        "- naming parameter x is deprecated",
        "- the parameter name bb is deprecated: use b instead",
        "- the parameter name bb is deprecated: use b instead",
        "- the parameter name f is deprecated (since 2.13.3): use p instead",
        "- the parameter name g is deprecated: use neu instead",
    ];
    assert_eq!(shown(&["-deprecation"], text).0, warnings);
    let summary = "- there were 6 deprecation warnings; re-run with -deprecation for details";
    assert_eq!(shown(&[], text).0, [summary]);
}

/// A call of an overloaded method warns of a deprecated name of an alternative its arity leaves
/// in, also where another alternative is called; dotty 3.9.0 shows two and counts three (#1292).
#[test]
fn deprecated_names_of_overload_alternatives_warn() {
    if universe().is_none() {
        return;
    }
    let text = "object O:
  def ov(@deprecatedName(\"old\") neu: Int) = neu
  def ov(old: String) = old.length
  def ox(@deprecatedName(\"old\") neu: Int, b: Int) = neu
  def ox(old: String) = old.length
def calls = O.ov(old = \"s\") + O.ox(old = \"t\") + O.ov(old = 1)
";
    let warning = "- the parameter name old is deprecated: use neu instead";
    assert_eq!(shown(&["-deprecation"], text).0, [warning, warning]);
    let summary = "- there were 3 deprecation warnings; re-run with -deprecation for details";
    assert_eq!(shown(&[], text).0, [summary]);
}

#[test]
fn deprecations_of_package_object_members_match_origins_without_the_object() {
    if universe().is_none() {
        return;
    }
    let text = "package object pk { @deprecated(\"use T\", \"1\") type CM[X] = pk.T[X] }
package pk {
  trait T[X]
  class U { def f(c: CM[Int]): Int = 1 }
  @annotation.nowarn(\"\"\"cat=deprecation&origin=pk\\.CM\"\"\")
  class V { def f(c: CM[Int]): Int = 1 }
  object W { @(deprecated @annotation.meta.companionMethod)(\"no\", \"1\") implicit class Plus(x: Int) { def plus = x } }
  object X { def m = new scala.collection.mutable.AnyRefMap[String, Int]() }
}
";
    let warning = "- type CM in package pk is deprecated since 1: use T";
    let named = "- class AnyRefMap in package scala.collection.mutable is deprecated since 2.13.16: \
                 Use `scala.collection.mutable.HashMap` instead for better performance.";
    assert_eq!(shown(&["-deprecation"], text).0, [warning, named]);
}

#[test]
fn implicit_conversion_definitions_warn_unless_enabled() {
    if universe().is_none() {
        return;
    }
    let text = "object M { implicit def i2s(i: Int): String = i.toString; implicit class R(c: Char) }
object N { import scala.language.implicitConversions; implicit def b2s(b: Byte): String = b.toString }
";
    let warning = "- Definition of implicit conversion method i2s should be enabled
by adding the import clause 'import scala.language.implicitConversions'
or by setting the compiler option -language:implicitConversions.
See the Scala docs for value scala.language.implicitConversions for a discussion
why the feature should be explicitly enabled.";
    assert_eq!(shown(&["-feature"], text).0, [warning]);
    assert_eq!(shown(&["-feature", "-language:implicitConversions"], text).0, Vec::<String>::new());
}

#[test]
fn conversion_uses_warn_but_into_targets() {
    if universe().is_none() {
        return;
    }
    let text = "import Conversion.into
class Text(val s: String)
object M { given Conversion[String, Text] = Text(_); def f(t: Text) = t; def g(t: into[Text]) = t; f(\"a\"); g(\"b\") }
object N { given Conversion[String, Text] = Text(_); def h1[X](x: X)(y: X) = (); def h(x: into[Text]) = { val y = h1(x); y(\"c\") } }
";
    let warning = "- Use of implicit conversion given instance given_Conversion_String_Text in object M should be enabled
by adding the import clause 'import scala.language.implicitConversions'
or by setting the compiler option -language:implicitConversions.
See the Scala docs for value scala.language.implicitConversions for a discussion
why the feature should be explicitly enabled.";
    assert_eq!(shown(&["-feature"], text).0, [warning]);

    let twice = text.replace("f(\"a\")", "f(\"a\"); f(\"c\")");
    assert_eq!(shown(&["-feature"], &twice).0, [warning, warning]);
}

#[test]
fn anonymous_classes_of_inline_methods_and_looping_implicits_warn() {
    if universe().is_none() {
        return;
    }
    let text = "trait S { def s: String }
object M {
  inline given S = new S { def s = \"\" }
  def plain = new S { def s = \"p\" }
  implicit def a: Int = a
  extension (x: Int) def twice: Int = x.twice
  extension (x: Int) def safe: Int = if x > 0 then (x - 1).safe else 0
  given c: Boolean = true.||(c)
  given d: Boolean = false.&&(d)
}
class B { def &&(b: Boolean): Boolean = b }
object L { given b: B = B(); given e: Boolean = b.&&(e) }
object I { lazy val x: Int = x + 1; val b = true; given e: Boolean = b && e; given g: Int = g + 1 }
";
    let loop_ = "- Infinite loop in function body";
    let anon = "E197 New anonymous class definition will be duplicated at each inline site";
    assert_eq!(shown(&[], text).0, [anon, loop_, loop_, loop_, loop_, loop_]);
}

#[test]
fn methods_calling_themselves_with_their_arguments_warn() {
    if universe().is_none() {
        return;
    }
    let text = "import scala.annotation.tailrec
object R {
  @tailrec def foo: Int = foo
  def swap(x: Int, y: Int): Int = swap(y, x)
  final def same(x: Int): Int = same(x)
  def grow(x: Int): Int = if x > 10 then x else grow(x + 1)
  def step(x: Int): Int = grow(x + 1)
  private def pp(s: String): String = { val t = s; pp(t) }
}
";
    let warning = "- Infinite recursive call";
    assert_eq!(shown(&[], text).0, [warning; 4]);
    let unused = "object Q { private def bippy(x: Int): Int = bippy(x) }\n";
    let shown = shown(&["-Wunused:privates"], unused).0;
    assert!(matches!(&shown[..], [w] if w.starts_with("E198")), "{shown:?}");
}

#[test]
fn deprecated_overriding_warns_at_a_class_inheriting_the_overriding_member() {
    if universe().is_none() {
        return;
    }
    let text = "trait A { def f: Int; def g(): Unit }
class B extends A { @deprecatedOverriding def f = 1; @deprecatedOverriding(\"no\", \"1\") def g() = () }
trait D extends A { override def f = 3; override def g() = () }
object E extends B, D
@deprecated object F extends B, D
class B2 { @deprecatedOverriding def h = 1 }
trait D2 extends B2 { override def h = 2 }
object E2 extends D2
trait T { @deprecatedOverriding def g: Int }
trait U { def g: Int = 3 }
object E4 extends T, U
object E5 extends B, D { @deprecated def old = 1; def k = old }
trait R { @deprecatedOverriding(\"old p\") def p: Int; @deprecatedOverriding(\"old q\") def q: Int }
trait N { def p: Int }
trait M { def q: Int = 1 }
abstract class E6 extends R with M with N
";
    let f = "- overriding method f in class B of type => Int is deprecated;
  method f in trait D of type => Int should be removed or renamed.";
    let warnings = [
        "- overriding method f in class B of type => Int is deprecated;
  method f in trait D of type => Int should be removed or renamed.",
        "- overriding method h in class B2 of type => Int is deprecated;
  method h of type => Int should be removed or renamed.",
        "- overriding method g in trait T of type => Int is deprecated;
  method g in trait U of type => Int should be removed or renamed.",
        f,
        "- overriding method q in trait R of type => Int is deprecated;\n  old q",
        "- method old in object E5 is deprecated",
    ];
    assert_eq!(shown(&["-deprecation"], text).0, warnings);
}

/// The diagnostics a run with compiler options `options` shows of `files`, compiled together, each
/// as its code and message.
fn shown_files(options: &[&str], files: &[&str]) -> Vec<String> {
    let options = lower::Options::checked(options).unwrap();
    let sources: Vec<SourceFile> =
        files.iter().enumerate().map(|(i, &text)| SourceFile::new(format!("f{i}.scala"), text)).collect();
    let compiled = lower::compile_sources(&mut universe().unwrap(), &sources, options.config, None);
    let (_, diags) = compiled.unwrap_or_else(|r| panic!("{}", r.one_line()));
    let shown = options.shown_warnings(diags, &sources);
    let code = |d: &syntax::diag::Diagnostic| d.id.map_or("-".into(), |id| id.code.to_string());
    shown.items.iter().map(|d| format!("{} {}", code(d), d.message)).collect()
}

#[test]
fn extensions_of_classes_not_open_of_other_files_warn_under_source_future() {
    if universe().is_none() {
        return;
    }
    let a = "package adhoc\nclass A\nopen class O\n";
    let b = "package adhoc
class B extends A
abstract class Ab
class C extends Ab, Serializable
class D extends O
class X extends Exception
object M { val a = new A {}; object E extends A }
";
    let explained = "- Unless class A is declared 'open', its extension in a separate file should be enabled
by adding the import clause 'import scala.language.adhocExtensions'
or by setting the compiler option -language:adhocExtensions.
See the Scala docs for value scala.language.adhocExtensions for a discussion
why the feature should be explicitly enabled.";
    let plain = explained.split_once("\nSee").unwrap().0;
    assert_eq!(shown_files(&["-source", "future", "-feature"], &[a, b]), [explained, explained, plain]);
    let enabled = ["-source", "future", "-feature", "-language:adhocExtensions"];
    assert_eq!(shown_files(&enabled, &[a, b]), Vec::<String>::new());
    assert_eq!(shown_files(&["-feature"], &[a, b]), Vec::<String>::new());
}

#[test]
fn ad_hoc_extensions_of_qualified_classes_warn_at_the_start_of_the_parent() {
    if universe().is_none() {
        return;
    }
    let options = lower::Options::checked(&["-source", "future", "-feature"]).unwrap();
    let a = SourceFile::new("a.scala", "package adhoc\nobject H { class I }\n");
    let b = SourceFile::new("b.scala", "package adhoc\nclass B extends adhoc.H.I\n");
    let sources = [a, b];
    let compiled = lower::compile_sources(&mut universe().unwrap(), &sources, options.config, None);
    let (_, diags) = compiled.unwrap_or_else(|r| panic!("{}", r.one_line()));
    let shown = options.shown_warnings(diags, &sources);
    let at: Vec<_> = shown.items.iter().map(|d| (d.offset, d.start)).collect();
    assert!(matches!(&at[..], [(Some(point), start)] if point == start), "{at:?}");
}

#[test]
fn extension_methods_hidden_by_members_of_their_receivers_warn() {
    if universe().is_none() {
        return;
    }
    let text = "class C { def f(x: Int): Int = x; def g(using s: String): Int = 1 }
object C:
  extension (c: C) def equals(that: Any): Boolean = false
  extension (c: C) def f(x: Int): Int = 2
  extension (c: C) def f(x: String): Int = 3
  extension (c: C) def g(using s: String): Int = 4
  extension (c: C) def g(x: Int): Int = 5
  extension (c: C) def hashCode: Int = 6
  extension (s: String) def length: Int = 7
  extension (s: String) def charAt(i: Long): Char = 'c'
  extension [T](x: T) def toString(i: Int): String = \"\"
  extension (x: List[Int]) def map(f: Int => Int): List[Int] = x
  extension (c: C)(using s: String) def f(x: Int): Int = 2
object X:
  opaque type D <: C = C
  object D:
    extension (d: D) def equals(that: Any): Boolean = false
object U1:
  opaque type S[+T] <: String = String
  extension (arr: S[Byte]) def length: Int = 0
object U2:
  opaque type S[+T] <: String = String
  extension [T <: S[Byte]](arr: T) def length: Int = 0
object N1:
  opaque type N = String
  extension (arr: N) def length: Int = 0
";
    let hidden = |name: &str, receiver: &str| {
        format!(
            "E194 Extension method {name} will never be selected from type {receiver}\nbecause {receiver} already has \
             a member with the same name and compatible parameter types."
        )
    };
    let expected = [
        hidden("equals", "C"),
        hidden("f", "C"),
        hidden("g", "C"),
        hidden("g", "C"),
        hidden("hashCode", "C"),
        hidden("length", "String"),
        hidden("f", "C"),
        hidden("equals", "D"),
        hidden("length", "S"),
        hidden("length", "S"),
    ];
    assert_eq!(shown(&[], text).0, expected);
}

#[test]
fn extension_methods_on_singleton_receivers_warn() {
    if universe().is_none() {
        return;
    }
    let text = "class C { def f(x: Int): Int = x }
object O { def f(x: Int): Int = x }
val c: C = C()
trait S { self: C => extension (s: this.type) def f(x: Int): Int = 0 }
object X1 { extension (o: O.type) def f(x: Int): Int = 0 }
object X2 { extension (o: c.type) def f(x: Int): Int = 0 }
object X3 { extension (o: 1) def +(x: Int): Int = 0 }
object X4 { extension (o: O.type) def f(x: String): Int = 0 }
";
    let shown: Vec<String> =
        shown(&[], text).0.iter().map(|w| w.split_once('\n').map_or(w.clone(), |(l, _)| l.into())).collect();
    let hidden = |name: &str, receiver: &str| {
        format!("E194 Extension method {name} will never be selected from type {receiver}")
    };
    assert_eq!(shown, [hidden("f", "O$"), hidden("f", "C"), hidden("+", "Int")]);
}

#[test]
fn value_discard_warns_but_for_unit_ascriptions_and_singleton_results() {
    if universe().is_none() {
        return;
    }
    let text = "object V {
  def g: Int = 1
  def a: Unit = g
  def b: Unit = (g: Unit)
  val buf = scala.collection.mutable.ListBuffer.empty[Int]
  def c: Unit = buf += 1
}
";
    let warning = "E175 discarded non-Unit value of type Int. Add `: Unit` to discard silently.";
    assert_eq!(shown(&["-Wvalue-discard"], text).0, [warning]);
    assert_eq!(shown(&[], text).0, Vec::<String>::new());
}

#[test]
fn a_discarded_value_of_an_uninferred_type_shows_no_type_variable() {
    if universe().is_none() {
        return;
    }
    let text = "trait Box[F[_], A] { def value: F[A] }
object M {
  def mk[A]: List[A] = Nil
  def two[F[_], B](n: Int): Box[F, B] = null
  def f(): Unit = mk
  def g(): Unit = two(1)
}
";
    let warning =
        |t: &str| format!("E175 discarded non-Unit value of type {t}. Add `: Unit` to discard silently.");
    let expected = [warning("List[Any]"), warning("Box[[_] =>> Any, Any]")];
    assert_eq!(shown(&["-Wvalue-discard"], text).0, expected);
}

#[test]
fn non_local_returns_warn() {
    if universe().is_none() {
        return;
    }
    let text = "object M { def f(xs: List[Int]): Int = { xs.foreach(x => if x > 0 then return x); 0 } }\n";
    let warning = "- Non local returns are no longer supported; use `boundary` and `boundary.break` in `scala.util` instead";
    assert_eq!(shown(&[], text).0, [warning]);
}

#[test]
fn for_comprehensions_with_val_definitions_over_overloaded_maps_warn() {
    let Some(mut u) = universe() else { return };
    let text = "def f(x: Int): (Int, Int) = (1, x)
val result: Iterable[(Int, Int)] =
  for
    (k, v) <- Map(1 -> 1, 2 -> 1, 3 -> 1)
    x      = k + v
    (a, b) = f(x)
    (y, z) <- Map(42 -> 27)
  yield (a+y, b+z)
val one = for (k, v) <- Map(1 -> 1); x = k; (y, z) <- Map(2 -> 3) yield x
val list = for k <- List(1); x = k; y = x; z <- List(2) yield y + z
val last = for (k, v) <- Map(1 -> 1); x = k; y = v yield (x, y)
";
    let message = "For comprehension with multiple val assignments may change result type in 3.8";
    assert_eq!(warnings(&mut u, text), [(3, message.to_owned()), (11, message.to_owned())]);
}

#[test]
fn matches_that_may_not_be_exhaustive_warn_with_their_counterexamples() {
    let sealed = "sealed trait T
case class A() extends T
case class B() extends T
object M { def f(t: T): Int = t match { case A() => 1 } }
";
    let warning = "E029 match may not be exhaustive.\n\nIt would fail on pattern case: B()";
    assert_eq!(shown(&["-Werror"], sealed), (vec![warning.into()], Some(lower::WERROR)));
    let Some(mut u) = universe() else { return };
    let text = "sealed trait S
case class A(x: Int) extends S
case object B extends S
final case class C(s: S, o: Option[Int]) extends S
enum Color { case Red, Green; case Rgb(r: Int) }
object M {
  def p1(s: S) = s match { case A(_) => 1; case C(A(_), _) => 3 }
  def p2(o: Option[S]) = o match { case Some(B) => 1; case None => 2 }
  def p3(t: (Boolean, Boolean)) = t match { case (true, _) => 1; case (_, false) => 2 }
  def p4(c: Color) = c match { case Color.Red => 1; case Color.Rgb(_) => 2 }
  def p5(l: List[Int]) = l match { case h :: t => 1 }
  def p6(o: Option[Option[Int]]) = o match { case Some(None) => 1; case None => 2 }
  val f: S => Int = { case A(_) => 1 }
}
";
    let fails =
        |cases: &str| format!("match may not be exhaustive.\n\nIt would fail on pattern case: {cases}");
    let expected = [
        (7, fails("B, C(B, _), C(C(_, _), _)")),
        (8, fails("Some(A(_)), Some(C(_, _))")),
        (9, fails("(false, true)")),
        (10, fails("Green")),
        (11, fails("Nil")),
        (12, fails("Some(Some(_))")),
        (13, fails("B, C(_, _)")),
    ];
    assert_eq!(warnings(&mut u, text), expected);
}

#[test]
fn exhaustive_partial_and_gadt_matches_do_not_warn() {
    let Some(mut u) = universe() else { return };
    let text = "import scala.util.{Try, Success, Failure}
sealed trait S
case class A(x: Int) extends S
case object B extends S
sealed trait Expr[T]
case class IntE(i: Int) extends Expr[Int]
case class BoolE(b: Boolean) extends Expr[Boolean]
object M {
  def a1(xs: List[S]) = xs.collect { case A(x) => x }
  def a2(xs: List[S]) = xs.collect(x => x match { case B => 1 })
  def a3[T](o: Option[T]) = o match { case Some(x) => 1; case None => 2 }
  def a4(e: Either[Int, String]) = e match { case Left(a) => 1; case Right(b) => 2 }
  def a5(t: Try[Int]) = t match { case Success(v) => v; case Failure(e) => 0 }
  def a6(x: Int | String) = x match { case _: Int => 1; case _: String => 2 }
  def a7(e: Expr[Int]) = e match { case IntE(_) => 1 }
  def a10(o: Option[Option[Nothing]]) = o match { case Some(None) => 1; case None => 2 }
  def a11(s: S) = (s: @unchecked) match { case A(_) => 1 }
  def a12(s: Seq[Int]) = s match { case Seq(a) => 1 }
}
";
    assert_eq!(warnings(&mut u, text), []);
}

#[test]
fn matches_with_uninhabited_fields_and_product_extractors_warn_as_dotty() {
    let Some(mut u) = universe() else { return };
    let text = "sealed trait Coverage
sealed abstract case class Range(min: Double, max: Double) extends Coverage
case object Empty extends Coverage
enum Eq[A, B] { case Refl[A]() extends Eq[A, A] }
enum T[A] { case S(witness: Eq[A, String]); case I(witness: Eq[A, Int]) }
final case class Pair(a: Int, b: Int)
object Unpack { def unapply(e: Pair): (a: Int, b: Int) = (e.a, e.b) }
object M {
  def mk(min: Double, max: Double): Coverage = if min < max then new Range(min, max) {} else Empty
  def meth(c1: Coverage, c2: Coverage): Coverage = (c1, c2) match {
    case (Empty, _) => Empty
    case (_, Empty) => Empty
    case (Range(a1, b1), Range(a2, b2)) => mk(a1 max a2, b1 min b2)
  }
  def test(tagged: T[Int]): Int = tagged match { case T.I(Eq.Refl()) => 0 }
  def unpack(p: Pair) = p match { case Unpack(_, _) => 1 }
  def w(x: W[Int]): Int = x match { case B1(Eq.Refl()) => 0 }
  def raw(n: Nd | Null): Int = n match { case null => 0; case _: RB[?] @unchecked => 1; case _: LL[?] @unchecked => 2 }
}
sealed abstract class Nd
final class RB[K](k: K) extends Nd
final class LL[K](k: K) extends Nd
sealed trait W[A]
case class A1[A](w: Eq[A, String]) extends W[A]
case class B1[A](w: Eq[A, Int]) extends W[A]
case class C1[A](w: Eq[A, Int]) extends W[A]
";
    let warning = "match may not be exhaustive.\n\nIt would fail on pattern case: C1(_)";
    assert_eq!(warnings(&mut u, text), [(17, warning.to_owned())]);
}

#[test]
fn matches_on_aliased_patterns_and_explicit_nulls_do_not_warn() {
    let Some(mut u) = universe() else { return };
    let text = "//> using options -Yexplicit-nulls
class C[K, V](m: scala.collection.mutable.Map[K, (Int, V)]) {
  private type LA = C.LL[K, V]
  def find(k: K): C.Node | Null = null
  def h(key: K): Int = m.getOrElse(key, null) match {
    case (o, v) => 1
    case null => 0
  }
  def get(key: K): V = find(key) match {
    case null => ???
    case nd => nd match {
      case nd: LA @unchecked => nd.value
      case nd: C.RB[K, V] @unchecked => nd.value
    }
  }
}
object C {
  sealed abstract class Node
  final class RB[K, V](var value: V) extends Node
  final class LL[K, V](var value: V) extends Node
}
";
    assert_eq!(warnings(&mut u, text), []);
}

#[test]
fn null_patterns_cover_the_null_of_a_union() {
    let Some(mut u) = universe() else { return };
    let text = "object M {
  def a(x: Int | Null): Int = x match { case i: Int => i; case null => 0 }
  def b(x: Boolean | Null): Int = x match { case true => 1; case false => 0; case null => 2 }
  def c(x: Int | Null): Int = x match { case i: Int => i }
}
";
    let warning = "match may not be exhaustive.\n\nIt would fail on pattern case: _: Null";
    assert_eq!(warnings(&mut u, text), [(4, warning.to_owned())]);
}

#[test]
fn matches_on_children_with_higher_kinded_parameters_do_not_warn() {
    let Some(mut u) = universe() else { return };
    let text = "sealed trait Cmd
case class HK[F[_]](f: F[Int]) extends Cmd
case object Ob extends Cmd
object M {
  def a(x: Cmd): Int = x match { case HK(_) => 1; case Ob => 2 }
  def b(x: (Cmd, Boolean)): Int = x match { case (_: HK[?], _) => 1; case (Ob, _) => 2 }
}
";
    assert_eq!(warnings(&mut u, text), []);
}

#[test]
fn type_tests_that_never_hold_warn_outside_inline_expansions_and_union_operands() {
    let Some(mut u) = universe() else { return };
    let text = "class K\nclass M\nfinal class F\n\
object UWarn:
  def isInt(x: Unit): Boolean = x.isInstanceOf[Int]
  def boxed(x: Unit): String = x match
    case v: scala.runtime.BoxedUnit => \"boxed\"
    case _ => \"other\"
  def g(i: M) = i.isInstanceOf[K]
  def o(x: M | F) = x.isInstanceOf[K]
  def p(x: M) = x.isInstanceOf[K | M]
  inline def il[T](x: T) = x.isInstanceOf[K]
  inline def im[T](x: T) = x match { case _: K => 1; case _ => 2 }
  inline def ipf(xs: List[M]) = xs.collect { case k: K => 1 }
  def c(x: M) = il(x) && im(x) == 1 && ipf(List(x)).isEmpty
";
    let never = "this will always yield false since";
    assert_eq!(
        warnings(&mut u, text),
        [
            (7, "Unreachable case".to_owned()),
            (5, format!("{never} type Unit is not a subclass of class Int")),
            (9, format!("{never} type M and class K are unrelated")),
            (10, format!("{never} type M | F is not a subclass of class K")),
        ]
    );
    let in_match = "class K\nclass M\nobject O { def m(x: M) = x match { case _: K => 1; case _ => 2 } }\n";
    let source = SourceFile::new("case.scala", in_match);
    let mut u = universe().unwrap();
    let Err(refusal) = lower::compile_with(&mut u, &source, Config::from_options(&[]), None) else {
        panic!("compiled: {in_match}")
    };
    let at = in_match.find("_: K").unwrap() as u32;
    let reported: Vec<(u32, Level, &str)> =
        refusal.diags.items.iter().map(|d| (d.start, d.level, d.message.as_str())).collect();
    let unreachable = "Unreachable case";
    assert_eq!(reported, [(at, Level::Warning, unreachable), (at, Level::Error, unreachable)]);
}

#[test]
fn type_tests_whose_arguments_are_not_checked_warn_also_for_is_instance_of_and_gadt_cases() {
    let Some(mut u) = universe() else { return };
    let text = "trait C[T]\nclass D[T]
object O {
  def a(x: Any) = x.isInstanceOf[List[String]]
  def b(x: Any) = (x: @unchecked).isInstanceOf[List[String]]
  def foo[T](x: C[T]) = x match { case _: D[T] => 1; case _: C[Int] => 2 }
  def again(from: Iterator[Int]): Boolean = from.isInstanceOf[Iterable[?]]
  type AnyC[X] = Any
  def co(x: Any) = x.isInstanceOf[Ops[?, AnyC, ?]]
  def inv(x: Any) = x.isInstanceOf[Inv[?, AnyC, ?]]
}
trait Ops[+A, +CC[_], +C]
trait Inv[A, CC[_], C]
";
    let warned = |what: &str, why: &str| {
        format!("the type test for {what} cannot be checked at runtime because {why}")
    };
    let mut found = warnings(&mut u, text);
    found.sort_by_key(|(line, _)| *line);
    assert_eq!(
        found,
        [
            (4, warned("List[String]", "its type arguments can't be determined from Any")),
            (6, warned("D[T]", "its type arguments can't be determined from C[T]")),
            (6, warned("C[Int]", "its type arguments can't be determined from C[T]")),
            (10, warned("Inv[?, O.AnyC, ?]", "its type arguments can't be determined from Any")),
        ]
    );
}

#[test]
fn failed_primitive_conversions_warn_with_the_source_type() {
    let Some(mut u) = universe() else { return };
    let source = "type B = Boolean\nobject O { def f(b: B): Int = b.asInstanceOf[Int]; def g = ().asInstanceOf[Char] }";
    let source = SourceFile::new("case.scala", source);
    let (_, diags) = lower::compile_with(&mut u, &source, Config::from_options(&[]), None).unwrap();
    let messages: Vec<&str> = diags.items.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "conversion from B to Int will always fail at runtime.",
            "conversion from Unit to Char will always fail at runtime."
        ]
    );
}
