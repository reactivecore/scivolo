// Givens for applications of a type constructor whose parameters have declared variances (#1471).

trait N[T] { def n: String }
def mk[T](s: String): N[T] = new N[T] { def n = s }
def found[T](using x: N[T]): Unit = println(x.n)

trait Low { given low: [T] => N[T] = mk("low") }
object N extends Low:
  given covariant: [F[+_, +_], A, B] => N[Set[F[A, B]]] = mk("covariant")
  given unary: [F[+_], A] => N[Option[F[A]]] = mk("unary")

/** Invariant in `A`, with a base class whose last two parameters are covariant. */
class Pairs[A, +B] extends PairOps[A, B, Pairs, Pairs[A, B]]
trait PairOps[A, +B, +CC[_, _], +C]

@main def constructorvariances(): Unit =
  found[Set[Either[Int, Int]]]
  found[Set[Map[Int, Int]]]
  found[Set[Pairs[Int, Int]]]
  found[Set[Int => Int]]
  found[Option[List[Int]]]
  found[Option[Set[Int]]]
  found[Option[Array[Int]]]
