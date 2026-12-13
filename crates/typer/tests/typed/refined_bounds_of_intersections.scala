import scala.reflect.Selectable.reflectiveSelectable

object Test:
  def left[T <: AnyRef { def a: Int }, V](x: T & V): Int = x.a
  def right[T <: AnyRef { def a: Int }](x: Product & T): Int = x.a
  def applied[F[X] <: AnyRef { def a: X }](x: F[Int]): Int = x.a
