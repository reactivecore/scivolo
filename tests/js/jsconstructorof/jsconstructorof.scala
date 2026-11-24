import scala.scalajs.js
import scala.scalajs.js.annotation._

@js.native
@JSGlobal("Date")
class MyDate(ms: Double) extends js.Object {
  def getTime(): Double = js.native
}

@js.native
@JSGlobal("Intl.Collator")
class Collator() extends js.Object

@js.native
@JSImport("events", "EventEmitter")
class Emitter() extends js.Object

object Jsconstructorof {
  def make[T <: js.Any](args: Any*)(implicit tag: js.ConstructorTag[T]): T = tag.newInstance(args*)

  def main(args: Array[String]): Unit = {
    val date = js.constructorOf[MyDate]
    println(js.Dynamic.newInstance(date)(5).getTime())
    println(js.constructorOf[Collator] == js.Dynamic.global.Intl.Collator)
    println(js.constructorOf[Emitter].name)
    println(make[MyDate](7).getTime())
    val tag = js.constructorTag[Emitter]
    println(tag.constructor == js.constructorOf[Emitter])
    println(js.special.instanceof(make[Emitter]()(using tag), js.constructorOf[Emitter]))
    val dateTag = js.constructorTag[MyDate]
    println(dateTag.newInstance(9).getTime())
    println(js.special.instanceof(tag.newInstance(), js.constructorOf[Emitter]))
    val typed = (js.constructorOf[MyDate]: js.Dynamic)
    println(Seq(js.constructorOf[MyDate], typed).distinct.size)
  }
}
