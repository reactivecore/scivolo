//> using scala 3.9.0
object classliteralcases:
  def boxed(c: Class[?]): Class[?] =
    c match
      case java.lang.Byte.TYPE    => classOf[java.lang.Byte]
      case java.lang.Integer.TYPE => classOf[java.lang.Integer]
      case _                      => c

  def main(args: Array[String]): Unit =
    println(boxed(java.lang.Integer.TYPE).getName)
    println(boxed(classOf[String]).getName)
