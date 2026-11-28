//! A macro of a library Scala 3.1 compiled, whose quotes go through `unpickleExpr` (nativelib's
//! `stackalloc[T](n: Int)`), expanded in the VM over the published library's NIR.

use macros::{Macros, VmMacros};
use std::path::Path;
use syntax::config::Config;
use syntax::source::SourceFile;
use tasty::Universe;

const SOURCE: &str = "import scala.scalanative.unsafe.*
object Alloc:
  def alloc(n: Int): Ptr[Byte] = stackalloc[Byte](n)
";

#[test]
fn macros_of_scala_3_1_libraries_expand() {
    let run = std::thread::Builder::new().stack_size(1 << 30).spawn(expand_and_lower);
    run.unwrap().join().unwrap();
}

fn expand_and_lower() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let tasty = typer::dump::library_jars(&root.join("ref/libs"));
    let Ok(nir) = libs::jars() else {
        assert!(std::env::var_os("CI").is_none(), "the Scala Native libraries are missing");
        return;
    };
    let mut vm = vm::Vm::new(vm::Classpath::with_jars(&[], &nir).unwrap()).unwrap();
    let source = SourceFile::new("alloc.scala", SOURCE);
    let sources = vec![SourceFile::new("alloc.scala", SOURCE)];
    let mut runner = VmMacros { vm: &mut vm, sources, settings: Default::default() };
    let mut u = Universe::open(&tasty).unwrap();
    let macros: &mut dyn Macros = &mut runner;
    let lowered = lower::compile_with(&mut u, &source, Config::default(), Some(macros));
    let (files, _) = lowered.map_err(|r| r.what).unwrap();
    assert!(files.iter().any(|f| f.name == "Alloc$"));
}
