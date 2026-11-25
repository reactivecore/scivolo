import scala.scalajs.js
import scala.scalajs.js.annotation.*

class Shape(val sides: Int) extends js.Object

object Shape {
  @JSExportStatic val unit: Int = 1
  @JSExportStatic("COUNT") var count: Int = 0
  @JSExportStatic def triangle(): Shape = { count += 1; new Shape(3) }
  @JSExportStatic def square(size: Int = 4): Shape = new Shape(size)
  @JSExportStatic def describe: String = "shapes"
  def plain: Int = 5
}

object Main {
  def main(args: Array[String]): Unit = {
    val ctor = js.constructorOf[Shape]
    println(ctor.unit)
    println(ctor.triangle().sides)
    println(ctor.square().sides)
    println(ctor.square(5).sides)
    println(ctor.COUNT)
    println(ctor.describe)
    Shape.count = 10
    println(ctor.COUNT)
    println(Shape.unit + Shape.plain)
  }
}
