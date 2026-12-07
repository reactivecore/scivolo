object boundnarrowing {
  class Base { def v: Any = 42 }
  class Road extends Base { override def v: Int = 43 }

  def f(x: Any): String = "any"
  def f(x: Int): String = "int"

  def narrowed[T <: Base { def v: Int }](t: T): String = f(t.v)
  def sum[T <: Base { def v: Int }](t: T): Int = t.v + 1

  def main(args: Array[String]): Unit = {
    println(narrowed(Road()))
    println(sum(Road()))
  }
}
