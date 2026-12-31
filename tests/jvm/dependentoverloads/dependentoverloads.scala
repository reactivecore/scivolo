import scala.annotation.targetName

trait Dep { type T; val value: T; class Inner { def text = "inner" }; val inner = new Inner }
object DInt extends Dep { type T = Int; val value = 5 }
object DString extends Dep { type T = String; val value = "s" }
class Gen[A](val a: A) { type E = A }

/** Overloaded methods whose parameter types name an earlier parameter. */
object dependentoverloads {
  def member(o: Dep, x: o.T): String = s"member $x"
  def member(o: Dep, x: o.T, y: o.T): String = s"members $x $y"
  def member(i: Int, s: String): String = "no member"
  def generic[A](o: Gen[A], x: o.E): String = s"generic $x"
  def generic(i: Int, s: String): String = "not generic"
  def function(o: Dep, f: o.T => Int): String = s"function ${f(o.value)}"
  def function(i: Int, f: Int => Int): String = s"plain function ${f(i)}"
  def inner(o: Dep, x: o.Inner): String = x.text
  def inner(o: Dep, x: Int): String = "Int"
  def crossed(o: Dep, p: Dep, x: o.T, y: p.T): String = "in order"
  @targetName("crossedOver") def crossed(o: Dep, p: Dep, x: p.T, y: o.T): String = "crossed"

  def main(args: Array[String]): Unit = {
    println(member(DInt, 3))
    println(member(DString, "x"))
    println(member(1, "x"))
    println(member(DInt, 1, 2))
    println(generic(new Gen(1), 3))
    println(generic(1, "s"))
    println(function(DInt, _ + 1))
    println(function(1, _ + 1))
    val d: Dep = DString
    println(inner(d, d.inner))
    println(inner(d, 1))
    println(crossed(DInt, DString, 1, "a"))
    println(crossed(DInt, DString, "a", 1))
  }
}
