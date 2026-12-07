import scala.reflect.Selectable.reflectiveSelectable

object StructuralBoundVal {
  def value[T <: AnyRef { val n: Int }](t: T): Int = t.n + 1
  def label[T <: AnyRef { val label: String }](t: T): String = t.label
}
