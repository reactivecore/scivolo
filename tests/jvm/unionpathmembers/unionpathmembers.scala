// A type member of a value that is one of two stands for what both give it.

trait Source { type R; def r: R; def put(x: R): String = "put " + x }
class Ints(val r: Int) extends Source { type R = Int }
class Named[T](val name: String)
object Named { given Named[Int] = Named("Int"); given Named[String] = Named("String") }

def read(s: Source): s.R = s.r
def named(s: Source)(using n: Named[s.R]): String = n.name

@main def unionpathmembers(): Unit = {
  val first = System.nanoTime() > 0
  val one: Source { type R = Int } = Ints(1)
  val two: Source { type R = Int } = Ints(2)
  val three = Ints(3)

  val v: Int = read(if first then one else two)
  println(v)
  println(named(if first then one else two))

  val either: one.type | two.type = two
  println(either.r + 1)
  println(either.put(4))
  val same: either.type = either
  val member: same.R = 5
  println(member + same.r)
  val both: one.type | three.type = three
  println(both.r + 1)

  def inc(s: one.type | two.type): Int = s.r + 1
  println(inc(one))
}
