trait Effect[F[_]]
sealed trait Body[-R]
sealed trait Part[-S] extends Body[S]
case class StreamBody[B, S](b: B) extends Part[S]
sealed trait Multi[S] extends Body[S]
case class MultiStream[S](parts: Seq[Part[S]]) extends Multi[S]
case class Plain(s: String) extends Body[Any]

class Backend:
  type R = Any & Effect[Option]
  def write(body: Body[R]): Option[Int] =
    body match
      case StreamBody(_) | MultiStream(_) => None
      case Plain(_)                       => Some(1)

sealed trait Expr[T]
case class I1(i: Int) extends Expr[Int]
case class I2(i: Int) extends Expr[Int]

def foo[T](e: Expr[T]): T = e match
  case I1(_) | I2(_) => 42
