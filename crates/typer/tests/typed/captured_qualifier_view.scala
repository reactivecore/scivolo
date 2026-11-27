import scala.math.Ordered.orderingToOrdered

object CapturedQualifierView {
  class Path[R, T] extends Selectable {
    type Fields = (ownerId: Path[R, Int], label: Path[R, String])
    def selectDynamic(name: String): Any = this
  }

  def owner(p: Path[?, String]) = p.ownerId
}
