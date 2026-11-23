//! Typing a unit after lowering another in the same universe, as the REPL does with its inputs:
//! the types lowering gives symbols stay out of typing.

use std::path::Path;
use syntax::source::SourceFile;
use tasty::Universe;

#[test]
fn a_library_trait_with_parameters_is_extended_after_a_lowered_unit_extends_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = typer::dump::library_jars(&root.join("../../ref/libs"));
    if !jars[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return;
    }
    let lib = root.join("tests/traitlib/lib/lib.jar");
    let mut u = Universe::open(&[&jars[..], &[lib]].concat()).unwrap();
    let first = "class First extends Curried(1)(2)\nclass H1 extends Helpers(1, \"a\"):\n  def show = b\n";
    let second = "class Second extends Curried(3)(4)\nclass H2 extends Helpers(2, \"b\"):\n  def show = b\n\
                  @main def second = println(Second().x + Second().sum + H2().z)\n";
    let units = [("first.scala", first), ("second.scala", second)];
    for (name, text) in units {
        let source = SourceFile::new(name.to_owned(), text.to_owned());
        lower::compile(&mut u, &source, &[]).unwrap_or_else(|r| panic!("{name}: {}", r.what));
    }
}
