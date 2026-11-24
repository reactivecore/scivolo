// refused: overloads of several Scala names of one JS name on unrelated traits on Scala.js
import scala.scalajs.js
import scala.scalajs.js.annotation.JSName

trait A
trait B
class AB extends A with B

class U extends js.Object {
  @JSName("h") def zz(x: A): String = "h-A"
  @JSName("h") def aa(x: B): String = "h-B"
}

object Main {
  def main(args: Array[String]): Unit =
    println((new U).asInstanceOf[js.Dynamic].h(new AB().asInstanceOf[js.Any]))
}
