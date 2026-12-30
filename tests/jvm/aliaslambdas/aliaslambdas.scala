import lib.*
@main def aliaslambdas(): Unit = {
  val d1: D1[?] = D1("k"); val d2: D2[?] = D2("k"); val d4: D4[?] = D4("k"); val d5: D5[?] = D5("k")
  val d6: D6[?] = D6("k"); val d7: D7[?] = D7("k"); val d8: D8[?] = D8("k"); val d9: D9[?, Int] = new D9[Int, Int](3) { override def on = this }
  val x1 = d1.on; println(x1.size + x1.b); println(x1.a)
  val x2 = d2.on; println(x2.size + x2.b)
  val x4 = d4.on; println(x4.head)
  val x5 = d5.on; println(x5(3))
  val x6 = d6.on; println(x6.values.sum)
  val x7 = d7.on; println(x7.b)
  val x8 = d8.on; println(x8.a.b + x8.b)
  println(d1.two._1.b)
  println(Array(d1.on).getClass); println(Array(d2.on).getClass); println(Array(d4.on).getClass)
  println(Array(d5.on).getClass); println(Array(d6.on).getClass); println(Array(d7.on).getClass)
  println(Array(d9.on).getClass); println(Array(x1, x1).getClass); println(Array(d9).getClass)
  println(tag(d1.on) + " " + tag(d6.on) + " " + tag(d9.on) + " " + tag(Option(d1.on)))
  println(pick(d1.on) + " " + pick(d2.on) + " " + pick(d6.on) + " " + pick(d7.on))
  def loc(d: D1[? <: String]) = d.on.a.length + d.on.b
  println(loc(D1("abc")))
}
