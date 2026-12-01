trait A { type M; type N }
type Of[X] = A { type M = X; type N = X }

object S:
  val a: Of[T.C] = T.O
  def main(args: Array[String]): Unit = println(a eq T.O)

object T:
  class C
  object O extends A { type M = T.C; type N = T.C }
