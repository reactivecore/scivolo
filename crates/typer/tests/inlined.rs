//! Expanding the inline calls of small inputs in `tests/inlined`, against the `Inlined` trees of
//! dotty 3.9.0's `inlining` phase recorded next to each in a `.check` file (`just typer-checks`);
//! for inputs with errors, only the diagnostics.

mod snippet;

use std::path::Path;
use syntax::config::Config;
use syntax::desugar::Desugar;
use syntax::names::Names;
use syntax::parse::Parser;
use syntax::source::SourceFile;
use tasty::Universe;
use typer::Units;
use typer::dump::dump;

#[test]
fn inlined_trees_match_dotty() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let Some(jars) = snippet::jars() else { return };
    let mut inputs: Vec<_> = std::fs::read_dir(root.join("tests/inlined"))
        .expect("tests/inlined")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.extension().is_some_and(|e| e == "scala"))
        .collect();
    inputs.sort();
    assert!(!inputs.is_empty());
    for input in inputs {
        let expected = std::fs::read_to_string(input.with_extension("check")).expect("a .check file");
        let text = std::fs::read_to_string(&input).expect("a test input");
        let options: Vec<&str> = text
            .lines()
            .filter_map(|l| l.strip_prefix("//> using options "))
            .flat_map(str::split_whitespace)
            .collect();
        let mut jars = jars.clone();
        jars.extend(classpath(&options).map(|j| root.join("../..").join(j)));
        let mut u = Universe::open(&jars).expect("the library");
        let source = SourceFile::new(input.to_string_lossy(), text.as_str());
        let actual = dump(&mut u, &source, &options, false, true);
        if expected.contains("\n== E ") {
            let codes = expected.contains("\n== C ");
            let shown = |l: &&str| l.starts_with("== ") && (codes || !l.starts_with("== C "));
            let diagnostics = |s: &str| s.lines().filter(shown).collect::<Vec<_>>().join("\n");
            assert_eq!(diagnostics(&actual), diagnostics(&expected), "{}", input.display());
        } else {
            assert_eq!(actual, expected, "{}", input.display());
        }
    }
}

/// A transparent inline method defining a sealed trait, called twice.
const SEALED_IN_INLINE: &str = "object Transp:
  transparent inline def nested: Int =
    sealed trait S
    object P extends S
    object Q extends S
    (Q: S) match
      case P => 1
      case Q => 2

  def run: Int = nested + nested
";

/// Types `text` as file `name` with its TASTy pickled; none without the library.
fn typed_unit(name: &str, text: &str) -> Option<Result<typer::Typed, typer::Fallback>> {
    let mut u = snippet::universe()?;
    let mut names = Names::default();
    let source = SourceFile::new(name, text);
    let mut p = Parser::new(&source, &mut names, Config::default());
    let root = p.parse();
    let cfg = p.s.cfg;
    let root = Desugar::new(&mut p.ast, p.s.names, &mut p.s.diags, &mut p.fresh, &source, cfg).unit(root);
    let mut units = <Units>::default();
    units.pickles_tasty = true;
    units.sources = vec![(source.clone(), 0)];
    Some(units.type_unit(&mut u, &mut p.ast, (p.s.names, &mut p.fresh), (root, cfg), None))
}

/// An inline method whose sealed trait has a child in each branch of an inline `if`.
const SEALED_CHILD_IN_INLINE_IF: &str = "import scala.deriving.Mirror
import scala.compiletime.summonInline
object Branch:
  inline def ordinal(inline b: Boolean): Int =
    sealed trait S
    object P extends S
    inline if b then
      object Q1 extends S
      summonInline[Mirror.SumOf[S]].ordinal(Q1)
    else
      object Q2 extends S
      summonInline[Mirror.SumOf[S]].ordinal(Q2)

  def run: Int = ordinal(false)
";

#[test]
fn a_sum_mirror_of_a_copy_that_lost_a_child_to_an_inline_if_is_refused() {
    let Some(typed) = typed_unit("branch.scala", SEALED_CHILD_IN_INLINE_IF) else { return };
    let Err(typer::Fallback::Unsupported { what, .. }) = typed else { panic!("not refused") };
    assert!(what.contains("inlining dropped"), "{what}");
}

#[test]
fn copies_of_a_sealed_class_pickle_the_copies_of_its_children() {
    let Some(typed) = typed_unit("transp.scala", SEALED_IN_INLINE) else { return };
    let Ok(typed) = typed else { panic!("refused") };
    let [pickled] = &typed.pickles[..] else { panic!("one pickled class expected") };
    let t = tasty::Tasty::parse(&pickled.tasty).expect("TASTy");
    let ast = tasty::Ast::parse(t.section("ASTs").expect("ASTs").bytes).expect("trees");
    let shown = tasty::dump(&ast, &t.names);
    let address = |line: &str, at: &str| -> u32 {
        let rest = &line[line.find(at).unwrap_or_else(|| panic!("{at} in {line}")) + at.len()..];
        rest[..rest.find(|c: char| !c.is_ascii_digit()).expect("an end")].parse().expect("an address")
    };
    let classes: Vec<[u32; 3]> = shown
        .lines()
        .filter(|l| l.contains("CLASSDEF S@"))
        .map(|l| [address(l, "CLASSDEF S@"), address(l, "Child.<init>[Q@"), address(l, "Child.<init>[P@")])
        .collect();
    assert_eq!(classes.len(), 3, "the method's class and two copies:\n{shown}");
    for &[s, q, p] in &classes {
        assert!(s < p && p < q, "children of S@{s} not its own, Q before P:\n{shown}");
    }
    assert!(classes.windows(2).all(|w| w[0][1] < w[1][0]), "copies sharing children:\n{shown}");
}

/// The jars of option `-classpath`.
fn classpath<'a>(options: &'a [&'a str]) -> impl Iterator<Item = &'a str> + 'a {
    options.windows(2).filter(|w| w[0] == "-classpath").flat_map(|w| w[1].split(':'))
}

/// An inline method folding a step over 22 elements, each call the argument of the next.
#[test]
fn nested_inline_calls_expand_within_a_time_budget() {
    let (open, close) = ("f[Int](".repeat(22), ")".repeat(22));
    let text = format!(
        "import scala.compiletime.erasedValue
trait Step {{ inline def apply[E](acc: List[String]): List[String] }}
class Names extends Step {{
  inline def apply[E](acc: List[String]): List[String] = name[E] :: acc
  inline def name[E]: String = inline erasedValue[E] match {{ case _: Int => \"Int\"; case _ => \"other\" }}
}}
object huge {{
  inline def fold(inline f: Step): List[String] = {open}Nil{close}
  def names: List[String] = fold(new Names)
}}
"
    );
    expands_in_time(&text);
}

/// Types `text` with its inline calls expanded, within ten seconds.
fn expands_in_time(text: &str) {
    let start = std::time::Instant::now();
    let Some(typed) = typed_unit("huge.scala", text) else { return };
    assert!(typed.is_ok(), "refused");
    assert!(start.elapsed().as_secs() < 10, "took {:?}", start.elapsed());
}

/// dotty reports an error for the mirror, it does not go on with the next case.
#[test]
fn a_summon_from_case_of_a_product_mirror_of_other_elements_is_refused() {
    let text = "import scala.deriving.Mirror
case class Foo(x: Int, s: String)
object misfit {
  inline def found[T]: Boolean = scala.compiletime.summonFrom { case _: T => true; case _ => false }
  def run: Boolean = found[Mirror.ProductOf[Foo] { type MirroredElemTypes = (Int, Int) }]
}
";
    let Some(typed) = typed_unit("misfit.scala", text) else { return };
    let Err(typer::Fallback::Unsupported { what, .. }) = typed else { panic!("not refused") };
    assert!(what.contains("mismatch"), "{what}");
}
