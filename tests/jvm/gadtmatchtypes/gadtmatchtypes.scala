// A match type reduced under the GADT bounds of a case, to a primitive and to a class.
sealed trait Tag[A]
case object IntTag extends Tag[Int]
case object StrTag extends Tag[String]

type Elem[X] = X match
  case Int    => String
  case String => Int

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

@main def gadtmatchtypes(): Unit =
  println(matched(IntTag, "abcdef"))
  println(matched(StrTag, 10))
  println(back(IntTag, "ab"))
  println(back(StrTag, 7))
