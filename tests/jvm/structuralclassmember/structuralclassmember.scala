import scala.reflect.Selectable.reflectiveSelectable

trait Box { type A; def put(x: A): Unit }
class IntBox extends Box { type A = Int; def a: Int = 1; def put(x: Int) = println(x + 1) }
class StrBox extends Box { type A = String; def a: String = "s"; def put(x: String) = println(x + "!") }

trait C { type T <: Box { def a: A }; def g(t: T): t.A = t.a; def f(t: T): Unit = t.put(t.a) }
object CI extends C { type T = IntBox }

object structuralclassmember {
  type B = Box { def a: A }
  def g[T <: Box { def a: A }](t: T): t.A = t.a
  def f[T <: Box { def a: A }](t: T): Unit = t.put(t.a)
  def h[T <: B](t: T): Unit = t.put(t.a)

  def main(args: Array[String]): Unit = {
    println(g(IntBox()))
    f(IntBox())
    println(CI.g(IntBox()))
    CI.f(IntBox())
    h(StrBox())
  }
}
