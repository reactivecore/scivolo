trait Has[F[_]]

given Has[Option] = new Has[Option] {}

trait Ops[F[_]]:
  extension (x: Int)(using Has[F])
    def shown: String = ""

given Ops[Option] = new Ops[Option] {}
given Ops[List] = new Ops[List] {}

object Test:
  val s = 1.shown
