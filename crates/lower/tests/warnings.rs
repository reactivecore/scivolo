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
