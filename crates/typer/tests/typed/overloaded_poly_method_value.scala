object Test {
  def nullToNone[K, V](tuple: (K, V)): (K, Option[V]) = (tuple._1, Option(tuple._2))
  def test: Unit = {
    val scalaMap: Map[String, String] = Map()
    val a = scalaMap.map(nullToNone)
    val a1: Map[String, Option[String]] = a
  }
}
