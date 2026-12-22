use std::path::Path;
use syntax::config::Config;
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
";
    let loop_ = "- Infinite loop in function body";
    let anon = "E197 New anonymous class definition will be duplicated at each inline site";
    assert_eq!(shown(&[], text).0, [anon, loop_, loop_, loop_]);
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
