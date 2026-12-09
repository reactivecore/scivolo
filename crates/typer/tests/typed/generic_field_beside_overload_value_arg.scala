class Fn[X](tag: String):
  def apply(f: X => X): String = s"Fn.apply $tag"

def inc(i: Int): Int = i + 1
def inc(s: String): String = s + "!"
def twice(i: Int): Int = i * 2

class C:
  val h: Fn[Int] = Fn[Int]("field")
  def h(f: Int => Int): Int = 7
  def a: String = h(twice)
  def b: String = h(inc)
  def c: Int = h(inc)

object Main:
  def main(args: Array[String]): Unit =
    val c = C()
    println(c.a)
    println(c.b)
    println(c.c)
