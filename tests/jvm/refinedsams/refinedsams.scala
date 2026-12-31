// Functions against single abstract method types refined by types, the traits defined last.

object Overloads {
  def bound(s: Below { type Q <: CharSequence }): String = "sam"
  def bound(s: Any): String = "any"
  def open[A](s: Below { type Q <: A }): String = "sam"
  def open(s: Any): String = "any"
}

object Singles {
  def bound(s: Below { type Q <: CharSequence }): Int = s.go(1)
  def open[A](s: Free { type Q <: A }): Int = s.go(2)
  def after[A](a: A)(s: Below { type Q <: A }): Int = s.go(3)
  def alias(s: Free { type Q = Int }): Int = s.go(4)
  def poly[A](s: Same[A] { type Q <: A }, a: A): A = s.same(a)
}

def next(i: Int): Int = i + 1

@main def refinedsams(): Unit = {
  println(Overloads.bound((i: Int) => i))
  println(Overloads.bound(next))
  println(Overloads.open((i: Int) => i))
  println(Singles.bound(i => i))
  println(Singles.bound(next))
  println(Singles.open(i => i))
  println(Singles.after("a")(i => i))
  println(Singles.alias(next))
  println(Singles.poly[String](x => "x" + x, "y"))
}

trait Below { type Q <: String; def go(a: Int): Int }
trait Free { type Q; def go(a: Int): Int }
trait Same[A] { type Q <: A; def same(a: A): A }
