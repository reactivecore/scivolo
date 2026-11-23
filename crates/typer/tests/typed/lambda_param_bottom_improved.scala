object Test:
  extension [A](xs: List[A])
    def foldl[B](acc: B)(f: (A, B) => B): B = ???

  val xs = List(1, 2, 3)

  val a = xs.foldl(List())((y, ys) => y :: ys)
  val b = xs.foldl(Nil)((y, ys) => y :: ys)
  def reverse[A](xs: List[A]) = xs.foldLeft(List())((ys, y) => y :: ys)
