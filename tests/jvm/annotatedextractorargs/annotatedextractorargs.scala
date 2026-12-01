case class Nested[U](child: List[U])
case object ChildDone

def size[U](x: Nested[U] | U | ChildDone.type): Int =
  x match
    case ChildDone               => 0
    case Nested[U @unchecked](t) => t.size
    case _                       => -1

def first[U](x: Nested[U]): Option[U] =
  x match
    case Nested[U @unchecked](h :: _) => Some(h)
    case _                            => None

object annotatedextractorargs:
  def main(args: Array[String]): Unit =
    println(size[Int](Nested(List(1, 2))))
    println(size[Int](ChildDone))
    println(size[Int](7))
    println(first(Nested(List("a", "b"))))
