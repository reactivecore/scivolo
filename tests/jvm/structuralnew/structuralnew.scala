import scala.reflect.Selectable.reflectiveSelectable

object Units { class M(val v: Int) }

class Road { def single: Units.type = { println("single"); Units } }

object structuralnew {
  def singleDirect(r: AnyRef { def single: Units.type }): Int = r.single.M(3).v
  def main(args: Array[String]): Unit = println(singleDirect(Road()))
}
