sealed trait Tag[A]
case object IntTag extends Tag[Int]
case object StrTag extends Tag[String]

sealed trait Sub[-A]
case object SubI extends Sub[Int]
case object SubS extends Sub[String]

object GadtMatches {
  type Elem[X] = X match
    case Int    => String
    case String => Int

  type Swap[X] = X match
    case String => Int
    case Int    => String

  type Outer[X] = Swap[X] match
    case Int    => Boolean
    case String => Long

  def back[T](tag: Tag[T], e: Elem[T]): String = tag match
    case IntTag =>
      val s: String = e
      s * 2
    case StrTag =>
      val i: Int = e
      (i * 3).toString

  def upper[T](s: Sub[T], e: Swap[T]): String = s match
    case SubI => val r: String = e; r + "!"
    case SubS => val r: Int = e; (r + 1).toString

  def nested[T](s: Sub[T], e: Outer[T]): String = s match
    case SubI => val r: Long = e; (r + 1).toString
    case SubS => val r: Boolean = e; (!r).toString

  def direct[T](tag: Tag[T], t: T): String = tag match
    case IntTag => t.toString
    case StrTag => t

  type Wrap[X] = X match
    case Int    => List[X]
    case String => Option[X]

  def wrapped[T](tag: Tag[T], w: Wrap[T]): Int = tag match
    case IntTag => val l: List[Int] = w; l.sum
    case StrTag => 0

  def ret[T](tag: Tag[T], e: Elem[T]): Elem[T] = tag match
    case StrTag => val i: Int = e; i + 1
    case IntTag => e
}
