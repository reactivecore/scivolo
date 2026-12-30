import scala.reflect.ClassTag

def tag[A](a: A)(using t: ClassTag[A]): String = t.toString

class Constant[A] extends (A => Int) { def apply(a: A) = 1 }

@main def joinedcollections(): Unit =
  val c = "x".nonEmpty
  val x = if c then List(1) else Set("a")
  println(x)
  println(List(List(1), Set(1)).map(_.size))
  println((if c then List(1, 2) else Set(3)).map(_ + 1))
  for i <- if c then Vector(1) else Set(2) do println(i)
  println(Map("a" -> List(1), "b" -> Set(2))("b").size)
  println(if c then Seq.empty else Set.empty)
  println(if c then Right(List(1)) else Right(Set(1)))
  println(tag(x) + tag(if c then Set(1) else Map(1 -> 2)))
  val f = if c then Constant[Int]() else List(1)
  println(f(5))
  val g = if c then List(7) else (i: Int) => i
  println(g(0))
