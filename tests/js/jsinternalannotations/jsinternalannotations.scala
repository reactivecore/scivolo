import scala.scalajs.js
import scala.scalajs.js.annotation.*

@js.native
trait Bag extends js.Any {
  @JSName("realName") def renamed: String = js.native
}

trait Opts extends js.Object {
  val size: js.UndefOr[Int] = js.undefined
  def label: String
}

sealed trait Shape extends js.Object
class Circle extends Shape

class Holder(val bag: Bag, hidden: Int = 1) extends js.Object with Opts {
  export bag.renamed
  def label: String = "holder"
  @JSName("cnt") var count: Int = hidden
  private def secret: Int = 2
  protected val inner: Int = 3
  def total(extra: Int = 4): Int = count + secret + inner + extra
  object nested extends js.Object {
    val deep: Int = 5
  }
  def anon(): js.Object = new js.Object {
    val local: Int = 6
  }
}

object Registry extends js.Object {
  val name: String = "registry"
}

class Plain {
  def plain: Int = 7
}

object JsInternalAnnotations {
  def main(args: Array[String]): Unit = {
    val bag = js.Dynamic.literal(realName = "r").asInstanceOf[Bag]
    val h = new Holder(bag)
    println(h.renamed)
    println(h.label)
    println(h.total())
    println(h.nested.deep)
    println(h.size)
    println(Registry.name)
    println(new Plain().plain)
    val shape: Shape = new Circle()
    println(shape.isInstanceOf[Circle])
  }
}
