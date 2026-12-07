import scala.reflect.Selectable.reflectiveSelectable

class Label(val s: String)

object StructuralBoundSelect {
  def defined[T <: AnyRef { def isDefined: Boolean }](t: T): Boolean = t.isDefined
  def length[T <: AnyRef { def length(): Int }](t: T): Int = t.length()
  def label[T <: AnyRef { def label: Label }](t: T): Label = t.label
}
