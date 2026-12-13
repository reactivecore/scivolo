object JdkInherited {
  def main(args: Array[String]): Unit = {
    val sb = new java.lang.StringBuilder("hello")
    val dst = new Array[Char](5)
    sb.getChars(0, 5, dst, 0)
    println(dst.mkString("-"))
    new java.lang.StringBuffer("world").getChars(0, 5, dst, 0)
    println(dst.mkString("-"))
  }
}
