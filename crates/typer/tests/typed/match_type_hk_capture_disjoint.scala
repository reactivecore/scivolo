class P[T]
class Q[F[_] <: List[?], T] extends P[F[T]]
type M[U] = U match
  case Q[f, t] => Int
  case P[t] => String
def m: M[P[Int]] = "reduced"
@main def run() = println((m: String).length)
