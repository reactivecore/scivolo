// A case's type applying a higher-kinded wildcard argument to a type its pattern binds: avoided
// by the wildcard's upper bound applied to a wildcard.
abstract class Op[B]
abstract class Coll[A]
abstract class Exp[T] { def get: T }

trait OpMap[A, B, C[X] <: Coll[X]] extends Op[C[B]] {
  val alloc: Exp[C[B]]
}

object Test {
  def f(x: Op[_]) = x match {
    case map: OpMap[_, _, _] => map.alloc.get
  }
}
