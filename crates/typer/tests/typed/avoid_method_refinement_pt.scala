import scala.reflect.Selectable.reflectiveSelectable

trait A
trait B

object Test:
  val r: A { def g: Int } = { class L extends A, B { def g = 1 }; new L }
  val n = r.g
