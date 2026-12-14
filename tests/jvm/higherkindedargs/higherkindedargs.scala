object HigherKindedArgs:
  enum Hoge[F[G[_]]] derives CanEqual:
    case A extends Hoge[[F[_]] =>> F[Int]]
    case B extends Hoge[[F[_]] =>> F[String]]

  enum Two[F[_], X] derives CanEqual:
    case C[Y](y: Y) extends Two[List, Y]

  case class Box[F[_[_], _]](n: Int) derives CanEqual

  class Curried[F[X] <: [A] =>> Any](val x: F[Int][String])
  trait Maker { type M[X] = [Y] =>> (X, Y); def make: M[Int][String] = (1, "m") }

  def inferred[F[X] <: [A] =>> Any](c: Curried[F]): F[Int][String] = c.x

  def main(args: Array[String]): Unit =
    println(Hoge.A)
    val b: Hoge[[F[_]] =>> F[String]] = Hoge.B
    println(b == Hoge.B)
    println(Two.C(1) == Two.C(1))
    println(Box[[F[_], X] =>> F[X]](1) == Box[[F[_], X] =>> F[X]](1))
    val c = new Curried[[X] =>> [A] =>> A]("s")
    println(c.x)
    println(inferred(c))
    println(new Maker {}.make)
