enum EQ[A, B]:
  case Refl[A]() extends EQ[A, A]

object O:
  def h[T](t: T, u: Int): T = t
  def h[T](t: T, u: String): T = t

object Test:
  def f[T](x: EQ[T, Int], a: Int): T = x match
    case EQ.Refl() => O.h[T]({ println("x"); a }, 1)
  def g[T](x: EQ[T, Int], a: Int, c: Boolean): T = x match
    case EQ.Refl() => if c then { println("x"); a } else a
