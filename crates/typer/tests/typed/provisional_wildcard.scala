class C[X](x: C[?]):
  def f: C[?] = this
class F[T <: F[?] & Number]
object O:
  type S1[X] = Set[S1[?]]
  type S2[X] <: Set[S2[?]]
  type A[X] = List[B[?]]
  type B[X] = Option[X]
  type D[X] = X match
    case Int => D[?]
