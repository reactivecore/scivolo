//! `@tailrec` methods that cannot become loops are errors, as dotty's `TailRec` reports them.

use std::path::Path;
use syntax::config::Config;
use syntax::source::SourceFile;
use tasty::Universe;

/// The errors of compiling `text` alone, none without the library jars.
fn errors(text: &str) -> Option<Vec<String>> {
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
        Err(r) => Some(r.diags.items.iter().map(|d| d.message.clone()).collect()),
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
