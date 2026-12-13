class Box {
  def long: Long = 5L
  def int: Int = 6
  def arr: Array[Int] = Array(1)
  def unit: Unit = ()
  def string: String = "s"
}

object Test {
  def boxed(x: Any): Any = x
  def attempt(name: String)(x: => Any): Unit =
    try { val r = x; println(s"$name $r ${r.getClass.getName}") }
    catch { case e: ClassCastException => println(s"$name CCE") }

  def longs(b: Box { def long: Int }): Unit = {
    attempt("long")(b.long)
    attempt("long boxed")(boxed(b.long))
    attempt("long ==")(b.long == 5)
    attempt("long <")(b.long < 6)
    attempt("long +")(b.long + 1)
    attempt("long Int") { val x: Int = b.long; x }
    attempt("long val") { val x = b.long; x }
    attempt("long string")("a" + b.long)
  }
  def ints(b: Box { def int: Boolean }, c: Box { def int: Long }): Unit = {
    attempt("int")(b.int)
    attempt("int boxed")(boxed(b.int))
    attempt("int Long") { val x: Long = c.int; x }
    attempt("int +")(c.int + 1)
  }

  def main(args: Array[String]): Unit = {
    val b = new Box
    longs(b.asInstanceOf[Box { def long: Int }])
    ints(b.asInstanceOf[Box { def int: Boolean }], b.asInstanceOf[Box { def int: Long }])
    val a = b.asInstanceOf[Box { def arr: Int }]
    attempt("arr")(a.arr.length)
    attempt("arr Int") { val x: Int = a.arr; x }
    val u = b.asInstanceOf[Box { def unit: Int }]
    attempt("unit Int") { val x: Int = u.unit; x }
    val s = b.asInstanceOf[Box { def string: Unit }]
    attempt("string val") { val x = s.string; x }
  }
}
