sealed trait As[+T]
case object AsBytes extends As[Array[Byte]]
case class Mapped[T, T2](raw: As[T], g: T => T2) extends As[T2]

sealed trait Inv[T]
case object IInt extends Inv[Int]
case object IStr extends Inv[String]
case class W[T](inv: Inv[T], v: T)

object NestedPatternBinds:
  def bytes(x: As[Int]): Int = x match
    case m: Mapped[t, Int] =>
      m.raw match
        case AsBytes => m.g(Array[Byte]())
        case _       => 0
    case _ => 0

  def wildcard[A](as: As[A]): Array[Byte] => A = as match
    case m: Mapped[_, A] @unchecked =>
      m.raw match
        case AsBytes => b => m.g(b)
        case _       => ???
    case _ => ???

  def invariant(x: Any): Int = x match
    case w: W[t] =>
      w.inv match
        case IInt => w.v + 1
        case IStr => w.v.length
    case _ => 0
