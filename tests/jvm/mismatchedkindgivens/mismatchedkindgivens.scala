class M[-T](val n: String)
trait Lo { given low: [T] => M[T] = M("low") }
object M extends Lo { given two: [F[+_, +_], A, B] => M[F[A, B]] = M("two") }
trait K[+A, +CC[_]]
trait Pair[+A, +B]
trait Other[+A] extends K[A, List]
trait Fitting[+A] extends Pair[A, Int]
trait Simple[+A]
def found[T](using m: M[T]): String = m.n

@main def mismatchedkindgivens(): Unit =
  println(found[Other[Int]])
  println(found[Fitting[Int]])
  println(found[Simple[Int]])
