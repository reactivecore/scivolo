//! Constant indices out of a tuple's bounds are errors, as dotty's `TupleOptimizations` reports them.

use std::path::Path;
use syntax::config::Config;
use syntax::source::SourceFile;
use tasty::Universe;

/// The errors of compiling `text` alone with their start offsets, none without the library jars.
fn errors(text: &str) -> Option<Vec<(usize, String)>> {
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
        Err(r) => Some(r.diags.items.iter().map(|d| (d.start as usize, d.message.clone())).collect()),
    }
}

/// Also E184 where a reduction reaches `Tuple.Elem[EmptyTuple, 0]`, not for a negative index
/// (#1298).
#[test]
fn constant_indices_out_of_bounds_are_errors() {
    let text = "object Test {
  def elem(xs: (Int, String)) = xs(2)
  def unknown(xs: NonEmptyTuple) = xs(-2)
  def ok(xs: (Int, String)) = xs(1)
  def neg(xs: (Int, String)) = xs(-1)
  def declared(xs: (Int, String)): Tuple.Elem[(Int, String), -1] = xs(-1)
}";
    let Some(errors) = errors(text) else { return };
    let line = |n: usize| text.lines().take(n - 1).map(|l| l.len() + 1).sum::<usize>();
    let no_match = "Match type reduction failed since selector EmptyTuple.type\nmatches none of the cases\n\n    case x *: xs => Any";
    assert_eq!(
        errors,
        [
            (line(2) + 6, no_match.to_string()),
            (line(2) + 35, "index out of bounds: 2".to_string()),
            (line(3) + 35, "index out of bounds: -2".to_string()),
            (line(5) + 34, "index out of bounds: -1".to_string()),
            (line(6) + 70, "index out of bounds: -1".to_string()),
        ]
    );
}
