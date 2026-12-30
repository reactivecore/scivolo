// Imports that only rename: an object or class of the file, packages and members.

import java as j
import scala as s
import scala.util as u
import u.Try as Attempt
import Uses as Renamed
import Plain as Bare

class Plain(val i: Int)

object Overloaded {
  def over(i: Int): String = "int"
  def over(s: String): String = "string"
  import over as o
  val both: String = o(1) + o("a")
}

class Holder {
  object In { val v = 5 }
  val f = 2
  def sum: Int = {
    import In as I
    import f as g
    I.v + g
  }
}

object Uses {
  val a = 3
  given Int = 5
  import given_Int as number
  def of(b: Bare): Int = b.i + number
}

@main def renamingimports(): Unit = {
  println(new j.util.ArrayList[Int]().size)
  println(s.math.max(1, 2))
  println(Attempt(1))
  println(Renamed.a)
  println(Renamed.of(new Bare(4)) + Renamed.of(Bare(5)))
  println(Overloaded.both)
  println(Holder().sum)
}
