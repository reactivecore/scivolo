//! `@tailrec` methods that cannot become loops are errors, as dotty's `TailRec` reports them.

use std::path::Path;
use syntax::config::Config;
use syntax::diag::Level;
use syntax::source::SourceFile;
use tasty::Universe;

/// The messages of compiling `text` alone, none without the library jars.
fn errors(text: &str) -> Option<Vec<String>> {
    refused_with(text).map(|messages| messages.into_iter().map(|(_, message)| message).collect())
}

/// The diagnostics of the refusal of `text` compiled alone, none without the library jars.
fn refused_with(text: &str) -> Option<Vec<(Level, String)>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let jars = typer::dump::library_jars(&root.join("ref/libs"));
    if !jars[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return None;
    }
    let mut u = Universe::open(&jars).unwrap();
    let source = SourceFile::new("case.scala", text);
    match lower::compile_with(&mut u, &source, Config::from_options(&[]), None) {
        Ok(_) => Some(Vec::new()),
        Err(r) => Some(r.diags.items.iter().map(|d| (d.level, d.message.clone())).collect()),
    }
}

#[test]
fn tailrec_methods_without_tail_calls_are_errors() {
    let text = "import scala.annotation.tailrec
class Open { @tailrec def overridable(x: Int): Int = if x == 0 then 0 else overridable(x - 1) }
abstract class Abstract { @tailrec def abs(x: Int): Int }
class Base { def g(x: Int): Int = x }
final class Sub extends Base { @tailrec override def g(x: Int): Int = if x == 0 then 0 else super.g(x - 1) }
object O {
  @tailrec def none(x: Int): Int = x
  @tailrec def notTail(x: Int): Int = if x == 0 then 0 else 1 + notTail(x - 1)
  @tailrec def inLambda(x: Int): Int = { val h = (y: Int) => inLambda(y); x }
  @tailrec def inLocal(x: Int): Int = { def h(y: Int): Int = inLocal(y); x }
  def outer(x: Int): Int = { @tailrec def loc(y: Int): Int = y; loc(x) }
}";
    let Some(errors) = errors(text) else { return };
    let not_applicable = "TailRec optimisation not applicable, method";
    assert_eq!(
        errors,
        [
            format!("{not_applicable} overridable is neither private nor final so can be overridden"),
            format!("{not_applicable} abs is abstract"),
            "Cannot rewrite recursive call: it targets a supertype".into(),
            format!("{not_applicable} none contains no recursive calls"),
            "Cannot rewrite recursive call: it is not in tail position".into(),
            "Cannot rewrite recursive call: it is not in tail position".into(),
            format!("{not_applicable} inLocal contains no recursive calls"),
            format!("{not_applicable} loc contains no recursive calls"),
        ]
    );
}

#[test]
fn calls_in_closures_finalizers_and_lazy_vals_are_not_in_tail_position() {
    let text = "import scala.annotation.tailrec
object O {
  @tailrec def byName(x: Int): Int = { def f(a: => Int) = a; f(byName(x)) }
  @tailrec def inTry(x: Int): Int = try { if x == 0 then 0 else inTry(x - 1) } finally ()
  @tailrec def inCatch(x: Int): Int = try { x } catch { case _: Exception => inCatch(x - 1) }
  @tailrec def lazyV(x: Int): Int = { lazy val v = lazyV(x - 1); if x == 0 then 0 else v }
  @tailrec def byNameArg(x: Int): Int = Option(x).getOrElse(byNameArg(x - 1))
}";
    let Some(errors) = errors(text) else { return };
    assert_eq!(errors, ["Cannot rewrite recursive call: it is not in tail position"; 4]);
}

#[test]
fn supertype_calls_compare_erased_signatures() {
    let text = "import scala.annotation.tailrec
class Base[T] { def g(x: T): Int = 0; def k(x: Int): Int = x }
final class Sub extends Base[Int] {
  @tailrec override def g(x: Int): Int = if x == 0 then 0 else super.g(x - 1)
  @tailrec override def k(x: Int): Int = { val b = new Base[String]; if x == 0 then 0 else b.k(x - 1) }
}";
    let Some(errors) = errors(text) else { return };
    assert_eq!(
        errors,
        [
            "TailRec optimisation not applicable, method g contains no recursive calls",
            "Cannot rewrite recursive call: it targets a supertype",
        ]
    );
}

#[test]
fn tailrec_methods_with_tail_calls_compile() {
    let text = "import scala.annotation.tailrec
final class C { @tailrec def count(x: Int, acc: Int): Int = if x == 0 then acc else count(x - 1, acc + 1) }
object O {
  @tailrec def loop(x: Int): Int = x match { case 0 => 0; case n => loop(n - 1) }
  @tailrec def both(x: Int): Boolean = x == 0 || both(x - 1)
  def outer(x: Int): Int = { @tailrec def go(y: Int): Int = if y > 0 then go(y - 1) else y; go(x) }
}";
    if let Some(errors) = errors(text) {
        assert!(errors.is_empty(), "{errors:?}");
    }
}

#[test]
fn calls_of_methods_without_parameter_clauses_are_tail_calls() {
    let text = "import scala.annotation.tailrec
object O {
  var n = 3
  @tailrec def sum: Int = if n == 0 then 0 else { n -= 1; 1 + sum }
  @tailrec def poly[T]: Int = if n == 0 then 0 else { n -= 1; poly[T] }
  final class C { @tailrec def onThis: Int = if n == 0 then 0 else { n -= 1; this.onThis } }
  def outer: Int = { @tailrec def go: Int = if n == 0 then 0 else { n -= 1; go }; go }
}";
    let Some(errors) = errors(text) else { return };
    assert_eq!(errors, ["Cannot rewrite recursive call: it is not in tail position"]);
}

/// `TailRec` runs after the pattern matcher, whose warning at the same position dotty shows too
/// (#1340).
#[test]
fn a_recursive_call_keeps_the_warning_of_the_pattern_matcher_on_it() {
    let text = "import scala.annotation.tailrec
object T { @tailrec def f(x: Int): Option[Int] = f(x) match { case Some(n) => f(n) } }";
    let Some(messages) = refused_with(text) else { return };
    let [(Level::Warning, first), (Level::Error, second)] = &messages[..] else { panic!("{messages:?}") };
    assert!(first.starts_with("match may not be exhaustive."), "{first}");
    assert_eq!(second, "Cannot rewrite recursive call: it is not in tail position");
}

/// dotty does not run `TailRec` after an error of erasure (#1340).
#[test]
fn an_error_of_erasure_leaves_out_the_errors_and_warnings_of_tail_recursion() {
    let text = "import scala.annotation.tailrec
class A
class B
object T {
  def h(x: A) = x match { case _: B => 1; case _ => 2 }
  def endless(x: Int): Int = endless(x)
  @tailrec def none(x: Int): Int = x
  @tailrec def around(x: Int, a: A): Int = 1 + around(a match { case _: B => 1; case _ => 2 }, a)
}";
    let Some(messages) = refused_with(text) else { return };
    let unreachable = |level| (level, "Unreachable case".to_owned());
    let (warning, error) = (unreachable(Level::Warning), unreachable(Level::Error));
    assert_eq!(messages, [warning.clone(), warning, error.clone(), error]);
}
