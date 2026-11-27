trait Head { def f(a: Array[AnyRef]): Any }
trait Mixed { def f(a: Array[AnyRef], n: Int): Any }
trait Generic[T] { def f(a: Array[AnyRef]): T }

object Test:
  def head(h: Head) = h.f(Array[AnyRef]("a", "b"))
  def mixed(m: Mixed) = m.f(Array.empty[AnyRef], 42)
  def generic[T](g: Generic[T]): T = g.f(Array[AnyRef]("c"))

  def main(args: Array[String]): Unit =
    println(head((x: Array[? >: AnyRef]) => x.headOption))
    println(mixed((x: Array[? >: AnyRef], n: Int) => (x.length, n)))
    val o: Option[?] = generic((x: Array[? >: AnyRef]) => x.headOption)
    println(o)
