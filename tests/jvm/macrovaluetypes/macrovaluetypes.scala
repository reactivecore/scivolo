@main def macrovaluetypes(): Unit = {
  val s = Tests.named { Tests.test("a") { 1 } }
  val t: Spec[Int] = s
  println(t.n)
  val c: Option[Int] = Tests.named(content(intBox))
  println(c)
}
