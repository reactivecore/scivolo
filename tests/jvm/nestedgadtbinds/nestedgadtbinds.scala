sealed trait As[+T, -R]
case object AsBytes extends As[Array[Byte], Any]
case class Mapped[T, T2, R](raw: As[T, R], g: (T, Int) => T2) extends As[T2, R]

sealed trait Inv[T]
case object IInt extends Inv[Int]
case object IStr extends Inv[String]
case class W[T](inv: Inv[T], v: T)

object Test:
  def run[A](as: As[A, Nothing]): String => A =
    as match
      case m: Mapped[_, A, Nothing] @unchecked =>
        m.raw match
          case AsBytes => s => m.g(s.getBytes("UTF-8"), 200)
          case _       => sys.error("not bytes")
      case _ => sys.error("not mapped")

  def invariant(x: Any): Int = x match
    case w: W[t] =>
      w.inv match
        case IInt => w.v + 1
        case IStr => w.v.length
    case _ => 0

  def main(args: Array[String]): Unit =
    println(run(Mapped[Array[Byte], Int, Nothing](AsBytes, (b, code) => b.length + code))("abc"))
    println(invariant(W(IInt, 41)))
    println(invariant(W(IStr, "abc")))
