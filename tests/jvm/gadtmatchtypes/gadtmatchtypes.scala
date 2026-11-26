// A match type reduced under the GADT bounds of a case, to a primitive and to a class, also
// under an upper bound only and nested.
sealed trait Tag[A]
case object IntTag extends Tag[Int]
case object StrTag extends Tag[String]

sealed trait Sub[-A]
case object SubI extends Sub[Int]
case object SubS extends Sub[String]

type Elem[X] = X match
  case Int    => String
  case String => Int

type Swap[X] = X match
  case String => Int
  case Int    => String

type Outer[X] = Swap[X] match
  case Int    => Boolean
  case String => Long

def matched[T](tag: Tag[T], e: Elem[T]): Int = tag match
  case IntTag => e.length
  case StrTag =>
    val i: Int = e
    i + 4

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

@main def gadtmatchtypes(): Unit =
  println(matched(IntTag, "abcdef"))
  println(matched(StrTag, 10))
  println(back(IntTag, "ab"))
  println(back(StrTag, 7))
  println(upper(SubI, "a"))
  println(upper(SubS, 41))
  println(nested(SubI, 9L))
  println(nested(SubS, false))
