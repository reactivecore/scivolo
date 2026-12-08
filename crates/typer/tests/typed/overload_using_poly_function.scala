object A {
  def use[T](using DummyImplicit): [B] => Any => Any = ???
  def use[T]: [B] => Any => Any = ???
  def pick(using DummyImplicit): [B] => Any => Any = ???
  def pick: [B] => Any => Any = ???
}
object Test {
  val a = A.use[Int]("asd")
  val b = A.pick("asd")
}
