//! Inputs whose typing must stay within a budget of subtype comparisons or their steps.

use std::path::Path;
use syntax::source::SourceFile;
use tasty::Universe;
use typer::dump::{dump, library_jars};

/// The universe after typing `text`; `None` without the library.
fn typed(text: &str) -> Option<Universe> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let jars = library_jars(&root.join("../../ref/libs"));
    if let Some(missing) = jars.iter().find(|j| !j.exists()) {
        assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
        return None;
    }
    let mut u = Universe::open(&jars).expect("the library");
    dump(&mut u, &SourceFile::new("steps.scala", text), &[], false, false);
    Some(u)
}

/// The subtype steps of typing `text`.
fn steps(text: &str) -> Option<u64> {
    typed(text).map(|u| u.budgets.subtype_steps)
}

/// The subtype comparisons started by typing `text`.
fn checks(text: &str) -> Option<u64> {
    typed(text).map(|u| u.profile.counters.subtype_checks)
}

/// dotty's tests/pos/i20521: a map literal of 200 entries of sequences of sets of constants.
#[test]
fn large_map_of_sets_of_constants() {
    let entries: Vec<String> = (2..200)
        .map(|i| format!("{i} -> Seq(Set({i}, {}), Set({i}, {}, {}, 2))", i - 1, i - 1, i / 2))
        .collect();
    let text = format!(
        "object LFSR {{\n  lazy val taps: Map[Int, Seq[Set[Int]]] = first\n  private def first = Map(\n    {}\n  )\n}}\n",
        entries.join(",\n    ")
    );
    let Some(steps) = steps(&text) else { return };
    assert!(steps < 20_000_000, "took {steps} steps");
}

/// The subtype comparisons of typing `depth` nested operators on `Int`s whose innermost argument is a
/// `BigInt`, as `2 * (1 + (3 * big))`: each call fails before its qualifier is converted.
fn nested_view_checks(depth: usize) -> Option<u64> {
    let mut e = "big".to_owned();
    for i in 0..depth {
        e = format!("{} {} ({e})", i % 5 + 1, if i % 2 == 0 { "*" } else { "+" });
    }
    checks(&format!("object Nested {{\n  val big = BigInt(5)\n  val n = {e}\n}}\n"))
}

/// Nested calls failing before a qualifier view, typed in comparisons linear in their depth.
#[test]
fn nested_calls_failing_before_a_qualifier_view() {
    let (Some(eight), Some(sixteen)) = (nested_view_checks(8), nested_view_checks(16)) else { return };
    assert!(sixteen < 3 * eight, "{eight} comparisons at depth 8, {sixteen} at depth 16");
}

/// The subtype comparisons of typing `depth` nested calls of one method `add` whose innermost argument
/// needs a view on the qualifier, as `M(1).add(M(2).add(w))` with `w: W` and a view `M => W`.
fn nested_single_view_checks(depth: usize) -> Option<u64> {
    let mut e = "w".to_owned();
    for i in 0..depth {
        e = format!("M({i}).add({e})");
    }
    checks(&format!(
        "import scala.language.implicitConversions\n\
         class M(val n: Int):\n  def add(o: M): M = M(n + o.n)\n\
         class W(val n: Int):\n  def add(o: W): W = W(n + o.n)\n\
         object M:\n  implicit def toW(m: M): W = W(m.n)\n\
         object Nested:\n  val w = W(5)\n  val n = {e}\n"
    ))
}

/// Nested calls of one method failing before a qualifier view, typed in comparisons linear in
/// their depth.
#[test]
fn nested_single_method_calls_failing_before_a_qualifier_view() {
    let (Some(eight), Some(sixteen)) = (nested_single_view_checks(8), nested_single_view_checks(16)) else {
        return;
    };
    assert!(sixteen < 3 * eight, "{eight} comparisons at depth 8, {sixteen} at depth 16");
}

/// Implicits that need one another and whose result types have an argument of a wrong kind, as cats'
/// `implicit def catsDataFunctorForIorT[F[_], A](implicit F: Functor[F]): Functor[IorT[F, A, *]]`
/// without `-Ykind-projector`: each is a candidate for its own class only.
#[test]
fn implicits_with_erroneous_type_arguments() {
    let traits: String = (0..4).map(|i| format!("trait T{i}[F[_]]\n")).collect();
    let implicits: String = (0..4)
        .map(|i| {
            let next = (i + 1) % 4;
            format!("  implicit def t{i}[F[_]](implicit F: T{next}[F]): T{i}[Of[F, Missing]] = ???\n")
        })
        .collect();
    let text =
        format!("class Of[F[_], A]\n{traits}object Test {{\n{implicits}  val x = implicitly[T0[List]]\n}}\n");
    let Some(u) = typed(&text) else { return };
    let searches = u.profile.counters.implicit_searches;
    assert!((1..100).contains(&searches), "{searches} searches");
}

/// Six givens of one signature, half of them with `(A, A)` written as `A *: A *: EmptyTuple`: each is
/// tried below none of the others.
#[test]
fn givens_whose_signatures_write_a_tuple_two_ways() {
    let givens: String = (0..6)
        .map(|i| {
            let pair = if i % 2 == 0 { "(A, A)" } else { "A *: A *: EmptyTuple" };
            format!("  given g{i}[T](using f: F[T], x: {pair}): F[T] = f\n")
        })
        .collect();
    let text = format!("class A\ntrait F[T]\nobject Test {{\n{givens}  val x = summon[F[Int]]\n}}\n");
    let Some(u) = typed(&text) else { return };
    let searches = u.profile.counters.implicit_searches;
    assert!((1..10).contains(&searches), "{searches} searches");
}

/// Aliases of a covariant class nested 200 levels deep, compared by their arguments within a time
/// budget.
#[test]
fn deeply_nested_aliases_of_a_covariant_class() {
    let text = "class L[+A]
type A1[X] = L[L[L[L[L[L[L[L[L[L[X]]]]]]]]]]
type A2[X] = A1[A1[A1[A1[A1[A1[A1[A1[A1[A1[X]]]]]]]]]]
type A3[X] = A2[A2[X]]
def f(x: A3[AnyVal]): String = \"deep\"
def f(x: Any): String = \"any\"
def test =
  val v: A3[Int] = new L
  f(v)
";
    let start = std::time::Instant::now();
    let Some(_) = steps(text) else { return };
    assert!(start.elapsed().as_secs() < 10, "took {:?}", start.elapsed());
}

/// dotty's tests/pos/i9479: an implicit search for an `Applicative` of a lambda over a union of
/// `Right` and `Left`, whose bounds propagate through nested unions; refused or typed within a
/// budget of steps.
#[test]
fn union_of_either_cases_found_implicitly() {
    let text = "trait Applicative[F[_]]
def traverse[F[_]: Applicative, A, B](as: List[A])(f: A => F[B]) = ???
object Test {
  implicit def eitherApplicative[A]: Applicative[[X] =>> Either[A, X]] = ???
  traverse(List(1, 2))(i => if (true) Right(i) else Left(i))
}
";
    let Some(steps) = steps(text) else { return };
    assert!(steps < 20_000_000, "took {steps} steps");
}

/// A parameter typed by a union of a type parameter and 24 case classes and objects, erased
/// within a time budget.
#[test]
fn wide_union_with_type_parameter() {
    let classes: String = (0..12).map(|i| format!("case class C{i}(i: Int)\ncase object D{i}\n")).collect();
    let parts: Vec<String> = (0..12).flat_map(|i| [format!("C{i}"), format!("D{i}.type")]).collect();
    let text = format!("{classes}def f[T](x: T | {}): Int = 1\n", parts.join(" | "));
    let start = std::time::Instant::now();
    let Some(_) = steps(&text) else { return };
    assert!(start.elapsed().as_secs() < 10, "took {:?}", start.elapsed());
}
