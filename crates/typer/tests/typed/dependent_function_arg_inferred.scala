object Test {
  val f: (x: Int) => Int = x => x

  def id[A, B](x: (y: A) => B) = x

  id(f)
}
