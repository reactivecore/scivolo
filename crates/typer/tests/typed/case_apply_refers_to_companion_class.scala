object Test {
  class D[T]

  case class C[T](x: D[T])

  object C {
    class C
  }

  val c = C.apply(new D[Int])
  val x: D[Int] = c.x
}
