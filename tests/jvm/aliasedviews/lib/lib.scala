/** Views on a value whose type is an alias of a type with another alias in it, as `ValidatedNec` of cats (#1579). */
object data {
  type Chain[+A] = ChainImpl.Type[A]
  object ChainImpl {
    type Base
    trait Tag extends Any
    type Type[+A] <: Base & Tag
  }
  type ValidatedChain[+E, +A] = Validated[Chain[E], A]
}
class Validated[+E, +A](a: A) { def toEither: Either[E, A] = Right(a) }
class Ops[A, B](e: Either[A, B]) {
  def leftMap[C](f: A => C): Either[C, B] = e.left.map(f)
}
object Syntax { implicit def toOps[A, B](e: Either[A, B]): Ops[A, B] = new Ops(e) }
