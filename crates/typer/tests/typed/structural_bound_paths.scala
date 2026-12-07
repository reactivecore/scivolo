import scala.reflect.Selectable.reflectiveSelectable

object Geo {
  class Label(val s: String)
  def label[T <: AnyRef { def label: Label }](t: T): String = t.label.s
}

class Box { type E }

trait C { type T; type A <: AnyRef { def get: T } }

class Outer {
  class In
  def read[U <: AnyRef { def make: In }](u: U): In = u.make
  type M <: AnyRef { def make: In }
}

object StructuralBoundPaths {
  val b: Box = Box()
  def path[T <: AnyRef { def item: b.E }](t: T): b.E = t.item
  def member(c: C)(a: c.A): c.T = a.get
  def made(o: Outer)(m: o.M): o.In = m.make
}
