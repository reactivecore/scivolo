object Test:
  def g[A](f: (A => Int) => Int): List[A] = Nil
  def h(k: String => Int): Int = k("ab")
  val r = g(x => h(x))
