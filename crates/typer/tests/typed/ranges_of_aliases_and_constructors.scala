trait T { type X; type F[_]; type G[A] <: List[A]; class K[A] }
class Inv[A]
class Con[-A]
class ConF[-G[_]]
class InvF[G[_]]
type M[A] = A match { case Int => String; case _ => Int }

def matched: (x: T) => Inv[M[x.X]] = ???
def contra: (x: T) => Con[M[x.X]] = ???
def abstractType: (x: T) => ConF[x.F] = ???
def boundedType: (x: T) => ConF[x.G] = ???
def innerClass: (x: T) => ConF[x.K] = ???

class C[A <: ConF[F], F[X] <: List[X]]
class D[A <: InvF[F], F[X] <: List[X]]
class E[A <: ConF[F], F[_]]
def f(x: Any) = x match
  case _: C[a, b] => 1
  case _: D[a, b] => 2
  case _: E[a, b] => 3
