//! Source versions other than 3.9: what the typer refuses where dotty's older rules apply.

mod snippet;

use syntax::names::Names;

fn typed(text: &str, source: &str) -> Result<(), String> {
    let Some(mut u) = snippet::universe() else { return Ok(()) };
    let option = format!("-source:{source}");
    snippet::type_text(&mut u, &mut Names::default(), text, &[option.as_str()]).map(|_| ())
}

const RANKED: &str = "class Base; class Sub extends Base
object R { given Base = Base(); given Sub = Sub(); val b = summon[Base] }";

const DEFINED_AFTER: &str = "object L { def g: Int = { given k: Long = 1L; given i: Int = summon[Long].toInt; given j: Long = 2L; i } }";

#[test]
fn implicit_priority_changes_are_refused_in_3_6_and_3_7_migration() {
    let refused = Err("implicit priority change between Scala 3.6 and 3.7".to_owned());
    assert_eq!(typed(RANKED, "3.5"), Ok(()));
    assert_eq!(typed(RANKED, "3.6"), refused);
    assert_eq!(typed(RANKED, "3.7-migration"), refused);
    assert_eq!(typed(RANKED, "3.7"), Ok(()));
}

#[test]
fn implicits_defined_after_the_search_are_found_below_3_4_and_refused_below_3_6() {
    let refused = Err("an implicit defined after the search in Scala 3.4 or 3.5".to_owned());
    let found = typed(DEFINED_AFTER, "3.3");
    assert!(found.as_ref().is_err_and(|e| e.contains("the candidates are ambiguous")), "{found:?}");
    assert_eq!(typed(DEFINED_AFTER, "3.4"), refused);
    assert_eq!(typed(DEFINED_AFTER, "3.5"), refused);
    assert_eq!(typed(DEFINED_AFTER, "3.6"), Ok(()));
}

const INLINE_RESULT: &str = "object I { transparent inline def mk(): Any = 1
def h[U](u: U)(v: U => Int): Int = v(u); val r = h(mk())(_ + 1) }";

#[test]
fn inline_results_are_constrained_by_wildcards_below_3_4() {
    assert_eq!(typed(INLINE_RESULT, "3.3"), Ok(()));
    assert_eq!(typed(INLINE_RESULT, "3.4"), Ok(()));
}

#[test]
fn legacy_constructs_are_errors_under_future_and_warnings_under_future_migration() {
    let cases = [
        ("object F { def inc(x: Int) = x + 1; val f = inc _ }", "eta-expansion is unnecessary"),
        ("object F { val xs = List(2, 1).sorted(Ordering.Int) }", "provided with a `using` clause"),
        ("object F { val Some(y) = Option(1) }", "is more specialized than"),
    ];
    for (text, error) in cases {
        assert_eq!(typed(text, "future-migration"), Ok(()), "{text}");
        assert!(typed(text, "future").is_err_and(|e| e.contains(error)), "{text}");
    }
}

const NOTHING_ARGUMENT: &str = "final class Bar[+F[_]]; object B { val b: Bar[Nothing] = new Bar[Nothing] }";

const PULL: &str = "abstract class Pull[+F[_], +O, +R]
object Pull:
  abstract class Terminal[+R] extends Pull[Nothing, Nothing, R]
  class StreamPullOps[F[_], O](self: Pull[F, O, Unit]):
    def flatMapOutput[F2[x] >: F[x], O2](): Pull[F2, O2, Unit] =
      self match
        case r: Terminal[?] => r
        case _              => ???
";

#[test]
fn nothing_arguments_of_any_kind_and_intersections_kept_apart_under_future() {
    assert_eq!(typed(NOTHING_ARGUMENT, "future"), Ok(()));
    assert!(typed(PULL, "future").is_err());
}

const CONTEXT_BOUND_ARGS: &str = "import scala.reflect.ClassTag
object C { def f[A: ClassTag](a: A): String = summon[ClassTag[A]].toString; val s = f(1)(ClassTag(classOf[Int])) }";

#[test]
fn explicit_context_bound_arguments_are_errors_from_3_5() {
    assert_eq!(typed(CONTEXT_BOUND_ARGS, "3.3"), Ok(()));
    assert_eq!(typed(CONTEXT_BOUND_ARGS, "3.4"), Ok(()));
    assert_eq!(typed(CONTEXT_BOUND_ARGS, "3.5-migration"), Ok(()));
    let error = typed(CONTEXT_BOUND_ARGS, "3.5");
    assert!(
        error.as_ref().is_err_and(|e| e.contains("Context bounds will map to context parameters")),
        "{error:?}"
    );
}

#[test]
fn source_versions_but_3_0_migration() {
    for v in ["3.0", "3.1", "3.2", "3.2-migration", "3.9-migration", "future-migration", "future"] {
        assert_eq!(typed("object V { val x = 1 }", v), Ok(()), "{v}");
    }
    assert_eq!(typed("object V { val x = 1 }", "3.0-migration"), Err("source version 3.0-migration".into()));
}

const REFINED_MATCH_LATER: &str = "class MultiMap[T <: AnyRef, K[_ <: T]](val size: Int) {
  def inserted(key: T)(value: K[key.type]): MultiMap[T, K] = new MultiMap[T, K](size + 1)
}
object P {
  type Service[K <: Key] = Platform.Service[K]
  def add[K0 <: Key](m: MultiMap[Key, Service], key: K0)(r: Ref[key.Protocol]): MultiMap[Key, Service] =
    m.inserted(key)(r)
}
abstract class Key { type Protocol }
final class Ref[-T](val name: String)
object Platform {
  type Aux[P] = Key { type Protocol = P }
  type Service[K <: Aux[_]] = K match {
    case Aux[t] => Ref[t]
  }
}
";

const SCRUTINEE_CLASS_LATER: &str = "object S {
  type Service[K <: Key] = Platform.Service[K]
  def rm(m: MultiMap[Key, Service], key: Key, r: Ref[?]): MultiMap[Key, Service] =
    m.removed(key.asKey)(r.asInstanceOf[Ref[key.Protocol]])
}
class MultiMap[T <: AnyRef, K[_ <: T]](val size: Int) {
  def removed(key: T)(value: K[key.type]): MultiMap[T, K] = new MultiMap[T, K](size - 1)
}
object Platform {
  type Aux[P] = Key { type Protocol = P }
  type Service[K <: Aux[_]] = K match {
    case Aux[t] => Ref[t]
  }
}
abstract class Key { type Protocol; def asKey: SKey[Protocol] }
final class Ref[-T](val name: String)
abstract class SKey[T] extends Key { type Protocol = T; def asKey: SKey[T] = this }
";

#[test]
fn legacy_match_types_on_refinements_of_members_typed_later_reduce() {
    assert_eq!(typed(REFINED_MATCH_LATER, "3.3"), Ok(()));
    assert_eq!(typed(SCRUTINEE_CLASS_LATER, "3.3"), Ok(()));
}
