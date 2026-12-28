import scala.jdk.CollectionConverters.*
import scala.jdk.FunctionConverters.*
import scala.language.implicitConversions

class Src
class Ints {
  def get: Int = 1
  def both(x: Int): String = "int"
  def gen[T](t: T): List[T] = List(t)
}
class Strs {
  def get: String = "s"
  def both(x: String): String = "string"
  def gen[T](t: T): Option[T] = Some(t)
}
class Hidden { private def seen: Int = 1; def use: Int = seen }
class Shown { def seen: Int = 2 }
class ViewInts { def r: Ints = new Ints; def p(): Ints = new Ints; def h: Hidden = new Hidden }
class ViewStrs { def r: Strs = new Strs; def p(): Strs = new Strs; def h: Shown = new Shown }

object Views {
  implicit def ints(s: Src): Ints = new Ints
  implicit def strs(s: Src): Strs = new Strs
  implicit def viewInts(s: Src): ViewInts = new ViewInts
  implicit def viewStrs(s: Src): ViewStrs = new ViewStrs
}

def length(l: java.util.List[Int]): Int = l.size

@main def deepenedviews(): Unit = {
  println(List(1, 2).asJava.size)
  println(List(1, 2).asJava.get(0))
  println(Vector("abc").asJava.get(0).length)
  println(Map(1 -> 2).asJava.get(1))
  val list: java.util.List[Int] = List(1, 2).asJava
  println(list)
  println(length(List(3).asJava))
  println(((x: Int) => x + 1).asJava.applyAsInt(3))

  import Views.*
  val s = new Src
  val i: Int = s.get
  val t: String = s.get
  println(s"$i $t ${s.get.length}")
  println(s.r.both(1) + s.r.both("a") + s.p().both("a"))
  println(s.gen("a").reverse)
  val l: List[Int] = s.gen(2)
  println(l)
  println(s.h.seen)
}
