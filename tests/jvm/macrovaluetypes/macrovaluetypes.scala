@main def macrovaluetypes(): Unit = {
  val s = Tests.named { Tests.test("a") { 1 } }
  val t: Spec[Int] = s
  println(t.n)
}
