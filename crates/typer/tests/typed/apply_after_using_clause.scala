trait Mon[F[_]]:
  type Context

class Wrap[F[_], C]:
  def apply[T](expr: T): List[T] = List(expr)

def async[F[_]](using am: Mon[F]): Wrap[F, am.Context] =
  new Wrap[F, am.Context]

given pm: Mon[List] = new Mon[List] { type Context = Int }

object Test:
  val r = async[List] { 42 }
  val s: List[String] = async[List]("a")
