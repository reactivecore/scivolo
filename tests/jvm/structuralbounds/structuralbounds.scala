import scala.reflect.Selectable.reflectiveSelectable

trait Definition[T] { def isDefined(obj: T): Boolean }

object Definition {
  implicit def ofAnyRef[T <: AnyRef { def isDefined(): Boolean }]: Definition[T] =
    new Definition[T] {
      def isDefined(obj: T): Boolean = obj.isDefined()
    }
}

class Box(v: Option[Int]) { def isDefined(): Boolean = v.isDefined }

object structuralbounds {
  def length[T <: AnyRef { def length(): Int }](t: T): Int = t.length()

  def defined[T <: AnyRef { def isDefined: Boolean }](t: T): Boolean = t.isDefined

  def main(args: Array[String]): Unit = {
    println(Definition.ofAnyRef[Box].isDefined(Box(Some(1))))
    println(Definition.ofAnyRef[Box].isDefined(Box(None)))
    println(length("abc"))
    println(defined(Some(1)))
  }
}
