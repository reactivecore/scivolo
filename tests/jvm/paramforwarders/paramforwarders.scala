object paramforwarders extends scala.util.matching.Regex("a+"):
  def main(args: Array[String]): Unit =
    val mirror = Class.forName(getClass.getName.stripSuffix("$"), true, getClass.getClassLoader)
    println(mirror.getMethod("pattern").invoke(null))
    println(mirror.getMethod("regex").invoke(null))
