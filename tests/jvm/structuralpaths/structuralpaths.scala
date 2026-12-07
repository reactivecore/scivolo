import scala.reflect.Selectable.reflectiveSelectable

object Geo {
  class Label(val s: String)
  class Road { def label: Label = Label("A1") }
  def label[T <: AnyRef { def label: Label }](t: T): String = t.label.s
}

class Box { type E }
class IntBox extends Box { type E = Int }
class Item { def item: Int = 6 }

trait C { type T; type A <: AnyRef { def get: T } }
object IntC extends C { type T = Int; type A = Cell }
class Cell { def get: Int = 41 }

class Outer(val k: Int) {
  class In(val v: Int)
  class Make { def make: In = In(k) }
  def read[U <: AnyRef { def make: In }](u: U): In = u.make
  type M <: AnyRef { def make: In }
}

class Road { val n: Int = 3 }

object structuralpaths {
  val b: IntBox = IntBox()
  def path[T <: AnyRef { def item: b.E }](t: T): Int = t.item + 1
  def member(c: C)(a: c.A): c.T = a.get
  def made(o: Outer)(m: o.M): o.In = m.make
  def value[T <: AnyRef { val n: Int }](t: T): Int = t.n + 1

  def main(args: Array[String]): Unit = {
    println(Geo.label(Geo.Road()))
    println(path(Item()))
    println(member(IntC)(Cell()) + 1)
    val o = Outer(5)
    println(o.read(o.Make()).v)
    println(made(o)(o.Make().asInstanceOf[o.M]).v + 1)
    println(value(Road()))
  }
}
