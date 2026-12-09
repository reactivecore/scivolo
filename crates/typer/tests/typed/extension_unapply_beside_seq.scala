object Wrap
extension (w: Wrap.type) def unapply(x: Int): Option[Int] = Some(x)
object Pair { def unapplySeq(x: Int): Option[Seq[Int]] = Some(Seq(x, x)) }
object Both { def unapplySeq(x: Int): Option[Seq[Int]] = Some(Seq(x)) }
extension (b: Both.type) def unapply(x: Int): Option[Int] = Some(x)
object Test {
  def seq(x: Int): Int = x match
    case Pair(a, b) => a + b
  def ext(x: Int): Int = x match
    case Both(a) => a
}
