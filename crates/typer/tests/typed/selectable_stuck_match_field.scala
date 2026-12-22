class Gen[T](vals: Map[String, Any]) extends Selectable {
  type Wrap[X] = X match {
    case Int => Long
  }
  type Fields = NamedTuple.Map[(x: T, y: Int), Wrap]
  def selectDynamic(name: String): Any = vals(name)
}

object SelectableStuckMatchField {
  def viaAbstract[T](g: Gen[T]) = g.x
  def reduced(g: Gen[Int]): Long = g.y
}
