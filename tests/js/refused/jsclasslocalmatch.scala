// refused: a type test of a local JS class
import scala.scalajs.js

object Main {
  def local(u: Int): Any = {
    class L extends js.Object {
      def get: Int = u
    }
    val l: Any = new L
    l match {
      case m: L => m.get
      case _    => "no"
    }
  }
}
