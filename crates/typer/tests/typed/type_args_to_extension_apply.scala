final class Box[+F[_], +O](val name: String)

object Box:
  val empty: Box[Nothing, Nothing] = Box("empty")

  implicit final class PureOps[O](private val self: Box[Nothing, O]) extends AnyVal:
    def apply[F[_]]: Box[F, O] = self.asInstanceOf[Box[F, O]]

object Main:
  val e: Box[Nothing, Byte] = Box.empty[Nothing]
  def main(args: Array[String]): Unit = println(e.name)
