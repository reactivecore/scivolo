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

/// A quote with a spliced type.
const SPLICED_TYPE: &str = "object Spliced:
  def f: List[String] = scala31.Scala31.single(\"a\")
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
    let refusal = lower(SPLICED_TYPE).unwrap_err();
    assert!(refusal.contains("does not support"), "{refusal}");
}
