class P[A, B](val a: A, val b: B)
trait L { def l = "l" }
trait R { def r = "r" }
class LR extends L with R

def apart(x: P[L, ?] & P[R, Int]) = x.a
def either(x: P[L, ?] | P[R, Int]) = x.a

@main def intersectionwildcards(): Unit =
  val both = P[LR, Int](LR(), 1).asInstanceOf[P[L, ?] & P[R, Int]]
  val lr: L & R = apart(both)
  println(lr.l + lr.r)
  println(either(P[R, Int](LR(), 2)).isInstanceOf[L])
