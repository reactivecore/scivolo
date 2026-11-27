object Test {
  val xs: List[String] = List("x", "y")
  val ns: List[Int] = List(1, 2)
  def a: Unit = for (s, n) <- xs.lazyZip(ns) do println(s * n)
  def b: List[String] = for ((s, n) <- xs.lazyZip(ns)) yield s * n
  def c: List[Int] = for ((x, y, z) <- ns.lazyZip(ns).lazyZip(ns)) yield x + y + z
}
