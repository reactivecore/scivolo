trait A:
  type T
  type F[X]
  type Q = F[T]
trait B[X] extends A:
  type T = X
trait C extends A:
  type F[X] = X
def test = summon[(B[Int] & C) <:< (A { type Q = Int })]
def both(x: B[Int] & C): x.Q = 1
