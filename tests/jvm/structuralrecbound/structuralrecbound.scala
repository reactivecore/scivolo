import scala.reflect.Selectable.reflectiveSelectable

class Twice { type A = Int; def a: Int = 4; val b: String = "b"; def c(n: Int): String = "c" * n }
class Pair { type A = String; def a: String = "pa"; val b: String = "pb"; def c(n: Int): String = "pc" + n }
class Putter { def put(x: String): Int = x.length }
class Liar { def a: Int = 1; val b: Int = 2; def c(n: Int): String = "lc" }

object structuralrecbound {
  type R = AnyRef { type A; def a: A; val b: String; def c(n: Int): String }
  def f[T <: AnyRef { type A; def a: A }](t: T): t.A = t.a
  def g[T <: R](t: T) = (t.a, t.b, t.c(2))
  def h[T <: R](mk: () => T) = mk().a
  def put(s: String)(t: AnyRef { def put(x: s.type): Int }): Int = t.put(s)

  def main(args: Array[String]): Unit = {
    println(f(Twice()))
    println(f(Pair()))
    println(g(Twice()))
    println(g(Pair()))
    println(h(() => Pair()))
    println(put("abc")(Putter().asInstanceOf[AnyRef { def put(x: "abc"): Int }]))
    println(try g(Liar().asInstanceOf[R]).toString catch { case e: ClassCastException => "ClassCastException" })
  }
}
