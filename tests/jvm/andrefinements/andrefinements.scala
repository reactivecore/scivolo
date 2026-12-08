import scala.reflect.Selectable.reflectiveSelectable

trait Box { type A; def put(x: A): Unit }
class IntBox extends Box { type A = Int; def a: Int = 1; def put(x: Int) = println(s"put $x") }
trait Other { def o: Int = 7 }
trait Sub extends Box { type A = Int }
class Both extends IntBox with Other with Sub

object andrefinements {
  def f4[T <: (Box & Other) { def a: A }](t: T): Int = { t.put(t.a); t.o }
  def f5[T <: (Box & Sub) { def a: A }](t: T): Int = t.a + 1
  def main(args: Array[String]): Unit = {
    println(f4(Both()))
    println(f5(Both()))
  }
}
