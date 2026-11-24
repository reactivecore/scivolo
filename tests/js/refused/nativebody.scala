// refused: nativebody.scala:8:26: Concrete members of JS native types may only call js.native.
import scala.scalajs.js
import scala.scalajs.js.annotation.JSGlobal

@js.native
@JSGlobal("Date")
class Nativebody extends js.Object {
  def getTime(): Double = 42.0
}

object Main {
  def main(args: Array[String]): Unit = println(new Nativebody().getTime())
}
