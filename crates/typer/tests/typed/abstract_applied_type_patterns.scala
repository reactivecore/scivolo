import scala.compiletime.ops.int.S

object AbstractAppliedTypePatterns:
  type Elem[N <: Int, H] = N match
    case 0     => H
    case S[n1] => String

  def elem[N <: Int, H](n: N, head: H): Elem[N, H] = n match
    case _: 0     => head
    case _: S[n1] => "more"

  type F[X]

  def f(x: Any): Any = x match
    case y: F[Int] => y
    case _         => "no"

  def g[G[_]](x: Any): G[Int] = x match
    case y: G[Int] => y
    case _         => ???
