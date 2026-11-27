final class Position
object Position { implicit val here: Position = new Position }

trait Informer {
  def apply(message: String, payload: Option[Any] = None)(implicit pos: Position): Unit
}

trait Spec {
  protected def info: Informer = new Informer {
    def apply(message: String, payload: Option[Any] = None)(implicit pos: Position): Unit = println(message)
  }
}

case class Box(name: String)

class BoxSpec extends Spec {
  private def info(name: String): Box = Box(name)

  def run(): Unit = println(info("b").name)
}
