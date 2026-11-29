// A case's type applying a higher-kinded wildcard, bounded by a type lambda whose parameter also
// occurs outside a class argument, to a type its pattern binds: reduced with the wildcard's upper
// bound, so the overload taking a `Cell[?]` is chosen.
trait Cell[A] { def name: String }
trait OpMap[B, C[X] <: Cell[X] & X] { val alloc: C[B] }

object Test {
  def g(c: Cell[?]): String = "cell"
  def g(a: Any): String = "any"

  def f(x: Any) = x match { case m: OpMap[_, _] => m.alloc }

  def h(x: Any) = g(f(x))
}
