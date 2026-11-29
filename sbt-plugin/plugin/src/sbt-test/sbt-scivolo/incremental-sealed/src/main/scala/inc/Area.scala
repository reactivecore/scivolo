package inc

object Area:
  def of(s: Shape): Int = s match
    case Circle(r) => 3 * r * r
