object primnullcast {
  def t(name: String)(body: => Any): Unit =
    try println(s"$name: ${body}")
    catch { case e: ClassCastException => println(s"$name: cce") }

  def nothingInt: Int = (??? : Nothing).asInstanceOf[Int]

  var count = 0
  def f: Unit = count += 1
  lazy val lz: Unit = count += 10

  def main(args: Array[String]): Unit = {
    val u: Unit = ()
    val i: Int = 1
    val c: Char = 'c'
    val d: Double = 2.5
    t("unit null")(u.asInstanceOf[Null])
    t("unit nothing")(u.asInstanceOf[Nothing])
    t("int null")(i.asInstanceOf[Null])
    t("int nothing")(i.asInstanceOf[Nothing])
    t("char null")(c.asInstanceOf[Null])
    t("double nothing")(d.asInstanceOf[Nothing])
    t("unit string")(u.asInstanceOf[String])
    try println(nothingInt)
    catch { case _: NotImplementedError => println("nothing int: nie") }
    t("def string")(f.asInstanceOf[String])
    t("def null")(f.asInstanceOf[Null])
    t("def nothing")(f.asInstanceOf[Nothing])
    t("lazy string")(lz.asInstanceOf[String])
    t("def any")(f.asInstanceOf[Any])
    println(count)
  }
}
