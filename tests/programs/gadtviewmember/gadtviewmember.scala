// A member of a type parameter selected through its GADT bounds, as `+` of `Int`, where a view
// to `java.lang.Integer` would give only protected members.
class Box[A](val a: A):
  def get: List[A] = List(a)

sealed trait Tag[A]
case object IntTag extends Tag[Int]
case object StrTag extends Tag[String]

def seen[T](tag: Tag[T], b: Box[T]): Int = tag match
  case IntTag => b.get.head + 3
  case StrTag => b.get.head.length

@main def gadtviewmember(): Unit =
  println(seen(IntTag, Box(7)))
  println(seen(StrTag, Box("hello")))
