//> using options -Yexplicit-nulls
package shapes

object WildcardResults {
  def values(l: List[Box[?]]) = l.map(_.get())
  val got = values(List(Box.of("b")))
}
