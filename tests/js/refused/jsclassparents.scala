// refused: 9:6: Non-native JS types cannot directly extend native JS traits.
import scala.scalajs.js

trait Plain
class Mixed extends js.Object with Plain

@js.native
trait Facade extends js.Object
class Impl extends js.Object with Facade

object Main {
  def main(args: Array[String]): Unit = println(new Impl)
}
