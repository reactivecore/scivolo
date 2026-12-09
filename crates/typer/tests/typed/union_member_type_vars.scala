object UnionMemberTypeVars {
  final class K
  final case class Writer[W, A](run: (W, A)) {
    def map[B](f: A => B): Writer[W, B] = ???
    def flatMap[B](f: A => Writer[W, B]): Writer[W, B] = ???
  }
  def set[W](w: W): Writer[W, Option[Boolean]] = ???
  def x1[A]: Writer[Vector[K], Option[A]] = ???

  val xs = List[K](new K)
  def more: Set[K] = Set(new K)
  val all: Set[K] = (if (xs.isEmpty) xs.toSet else Set.empty) ++ more
  val written = (if (xs.isEmpty) x1[Boolean] else set(Vector.empty[K])).flatMap(a => x1[K].map(b => ()))

  class A[D](var f: D) {
    def m2(p1: D = f, p2: D = f): Unit = {}
  }
  def m1(): A[Short] = new A(10)
  def both(p: Short) = (if (xs.isEmpty) new A(66) else m1()).m2(p1 = p, p2 = p)
}
