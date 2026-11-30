object Surrogates {
  final val lone = "\uD800"
  inline val inl = "a\uDC00b"

  def show(s: String): String = s.map(c => c.toInt.toHexString).mkString(" ")

  def main(args: Array[String]): Unit = {
    val s = "x\uD83Dy"
    println(show(s))
    println(show(lone))
    println(show(lone + "z"))
    println(show(inl))
    println(show("\uDFFF" + 1))
    val t: String = "\uD800"
    t match {
      case "\uD800" => println("matched")
      case _ => println("not matched")
    }
  }
}
