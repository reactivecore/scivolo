//> using options -Yexplicit-nulls
object StringPlusNulls {
  def plain(a: String, b: String) = a + b
  def lam(l: List[String]) = l.map(_ + "x")
  def withAny(a: String, b: Any) = a + b
  def concat(a: String, b: String) = a.concat(b)
}
