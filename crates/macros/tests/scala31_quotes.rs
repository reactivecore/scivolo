//! Macros of libraries Scala 3.1 compiled, whose quotes go through `unpickleExpr`, expanded in the
//! VM over the published library's NIR: nativelib's `stackalloc[T](n: Int)`, and
//! `tests/macros/lib/scala31.jar` (`just scala31-fixture`).

use macros::{Macros, VmMacros};
use std::path::Path;
use syntax::config::Config;
use syntax::source::SourceFile;
use tasty::Universe;

const STACKALLOC: &str = "import scala.scalanative.unsafe.*
object Alloc:
  def alloc(n: Int): Ptr[Byte] = stackalloc[Byte](n)
";

/// A term hole whose argument is a term of the quote, which the hole takes as a function of the
/// `Quotes`.
const HOLE_ARG: &str = "object Use:
  def f: Int = scala31.Scala31.plusOne(4)
";

/// Quotes with one and two spliced types.
const SPLICED_TYPE: &str = "object Spliced:
  def f: List[String] = scala31.Scala31.single(\"a\")
  def g: Map[Int, String] = scala31.Scala31.entry(1, \"a\")
";

/// Type quotes without and with a type hole; a condition is a constant only once the macro ran.
const TYPE_QUOTE: &str = "object TypeQuote:
  inline def check(inline b: Boolean): Int = inline if b then 1 else scala.compiletime.error(\"no\")
  inline def not(inline b: Boolean): Int = inline if b then scala.compiletime.error(\"no\") else 1
  def f: Int = check(scala31.Scala31.isStrings(Map(\"a\" -> List(\"b\"))))
  def g: Int = not(scala31.Scala31.isStrings(1))
  def h: Int = check(scala31.Scala31.isListOf[Int](List(1)))
  def i: Int = not(scala31.Scala31.isListOf[String](List(1)))
";

#[test]
fn macros_of_scala_3_1_libraries_expand() {
    let run = std::thread::Builder::new().stack_size(1 << 30).spawn(expand_and_lower);
    run.unwrap().join().unwrap();
}

fn expand_and_lower() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture = root.join("tests/macros/lib/scala31.jar");
    let mut tasty = typer::dump::library_jars(&root.join("ref/libs"));
    tasty.push(fixture.clone());
    let Ok(nir) = libs::jars() else {
        assert!(std::env::var_os("CI").is_none(), "the Scala Native libraries are missing");
        return;
    };
    let mut vm = vm::Vm::new(vm::Classpath::with_jars(&[fixture], &nir).unwrap()).unwrap();
    let mut lower = |source: &str| {
        let file = SourceFile::new("use.scala", source);
        let sources = vec![SourceFile::new("use.scala", source)];
        let mut runner = VmMacros { vm: &mut vm, sources, settings: Default::default() };
        let mut u = Universe::open(&tasty).unwrap();
        let macros: &mut dyn Macros = &mut runner;
        let lowered = lower::compile_with(&mut u, &file, Config::default(), Some(macros));
        lowered.map(|(files, _)| files.into_iter().map(|f| f.name).collect::<Vec<_>>()).map_err(|r| r.what)
    };

    assert!(lower(STACKALLOC).unwrap().iter().any(|f| f == "Alloc$"));
    assert!(lower(HOLE_ARG).unwrap().iter().any(|f| f == "Use$"));
    assert!(lower(TYPE_QUOTE).unwrap().iter().any(|f| f == "TypeQuote$"));
    assert!(lower(SPLICED_TYPE).unwrap().iter().any(|f| f == "Spliced$"));
    let wrong = TYPE_QUOTE.replace("= not(", "= check(");
    assert_eq!(lower(&wrong).unwrap_err(), "type errors");
}
