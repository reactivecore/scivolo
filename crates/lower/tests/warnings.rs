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
