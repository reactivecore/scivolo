// `using` arguments of `implicit` clauses: the parameters not named get implicit arguments.
def add(implicit i: Int, j: Int): Int = i + j
def times(implicit i: Int, j: String): String = j * i
def head[A](a: A)(implicit l: List[A], o: Ordering[A]): A = l.sorted.head
def default(implicit i: Int, j: Int = 100): Int = i + j

@main def implicitclauseargs(): Unit =
  implicit val i0: Int = 42
  implicit val li: List[Int] = List(3, 2)
  println(add(using j = 27))
  println(add(using i = 1))
  println(add(using 1))
  println(times(using j = "a").length)
  println(head(1)(using o = Ordering.Int.reverse))
  println(head(1)(using l = List(5, 4)))
  println(default(using j = 1))
  println(default(using i = 1))
