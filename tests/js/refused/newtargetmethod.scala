// refused: 5:27: Illegal use of js.`new`.target.
import scala.scalajs.js

class Newtargetmethod extends js.Object {
  def target: js.Dynamic = js.`new`.target
}

object Main {
  def main(args: Array[String]): Unit = println(new Newtargetmethod().target)
}
