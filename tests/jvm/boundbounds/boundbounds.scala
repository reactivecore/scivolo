import scala.reflect.Selectable.reflectiveSelectable

class Good { val b: String = "gb"; def c(n: Int): Int = n + 1 }

object boundbounds {
  def h[U <: AnyRef { val b: String }, T <: U](t: T): String = t.b
  def k[V <: AnyRef { def c(n: Int): Int }, U <: V, T <: U](t: T): Int = t.c(41)
  def main(args: Array[String]): Unit = {
    println(h(Good()))
    println(k(Good()))
  }
}
